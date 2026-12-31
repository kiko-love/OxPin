// X11 primary desktop and native glyph/OCR adapters. Never capture an XWayland
// root: it does not contain the complete desktop and could produce a black image.
#include "host.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <X11/extensions/shape.h>
#include <X11/extensions/XTest.h>
#include <pango/pangocairo.h>
#include <libsecret/secret.h>
#include <tesseract/capi.h>
#include <unistd.h>
#include <stdio.h>

static _Thread_local Display *connection;
static _Thread_local bool failed;
static int handle_error(Display *d,XErrorEvent *event) {
    (void)d;(void)event;
    // Windows may disappear during geometry queries.
    failed=true;return 0;
}
static Display *display(void) {
    if(!connection) connection=XOpenDisplay(NULL);
    failed=false;return connection;
}
void ox_start(void){XInitThreads();XSetErrorHandler(handle_error);}
bool ox_display(int *r){
    Display *d=display(); if(!d)return false;
    int screen=DefaultScreen(d);
    r[0]=r[1]=0;r[2]=DisplayWidth(d,screen);r[3]=DisplayHeight(d,screen);
    return r[2]>0 && r[3]>0;
}
bool ox_capture(int x,int y,int w,int h,uint8_t *out){
    int r[4];const char *session=getenv("XDG_SESSION_TYPE");
    if((session && !strcmp(session,"wayland"))||getenv("WAYLAND_DISPLAY"))return false;
    if(!ox_display(r)||x<0||y<0||w>r[2]-x||h>r[3]-y)return false;
    Display *d=display(); XImage *im=XGetImage(d,DefaultRootWindow(d),x,y,w,h,AllPlanes,ZPixmap);
    if(!im)return false;
    bool valid=im->red_mask==0xff0000 && im->green_mask==0xff00 && im->blue_mask==0xff;
    if(valid)for(int j=0;j<h;++j){
        uint8_t *dst=out+j*w*4;
        if(im->bits_per_pixel==32 && im->byte_order==LSBFirst){
            memcpy(dst,im->data+j*im->bytes_per_line,w*4);
            for(int k=3;k<w*4;k+=4)dst[k]=255;
        }else for(int i=0;i<w;i++){
            unsigned long px=XGetPixel(im,i,j);
            dst[i*4]=px;dst[i*4+1]=px>>8;dst[i*4+2]=px>>16;dst[i*4+3]=255;
        }
    }
    XDestroyImage(im);return valid && !failed;
}
bool ox_cursor(int *pt){
    Display *d=display(); if(!d)return false;
    Window root,child;int x,y;unsigned int state;
    return XQueryPointer(d,DefaultRootWindow(d),&root,&child,pt,pt+1,&x,&y,&state);
}
uint32_t ox_epoch(void){
    Display *d=display(); if(!d)return 0;
    return XGetSelectionOwner(d,XInternAtom(d,"CLIPBOARD",False));
}
static Window property(Display *d,Window w,const char *name){
    Atom type;int fmt;unsigned long count,remaining;
    unsigned char *p=NULL;
    Window v=0;
    if(XGetWindowProperty(d,w,XInternAtom(d,name,False),0,1,False,AnyPropertyType,&type,&fmt,&count,&remaining,&p)==Success && p && count && fmt==32)
        v=*(unsigned long*)p;
    if(p)XFree(p);
    return v;
}
bool ox_foreground(char *name,int capacity){
    Display *d=display();if(!d)return false;
    Window active=property(d,DefaultRootWindow(d),"_NET_ACTIVE_WINDOW");
    if(!active)return false;
    unsigned long pid=property(d,active,"_NET_WM_PID");
    if(!pid)return false;
    char path[96];snprintf(path,sizeof(path),"/proc/%lu/comm",pid);
    FILE *f=fopen(path,"r");if(!f)return false;
    bool ok=fgets(name,capacity,f)!=NULL;fclose(f);
    if(ok)name[strcspn(name,"\n")]=0;
    return ok;
}
static bool geometry(Display *d,Window w,int *r){
    XWindowAttributes a;Window child;
    if(!XGetWindowAttributes(d,w,&a)||a.map_state!=IsViewable)return false;
    r[2]=a.width;r[3]=a.height;
    return XTranslateCoordinates(d,w,DefaultRootWindow(d),0,0,r,r+1,&child);
}
Id ox_target(int x,int y,int *r){
    Display *d=display();if(!d)return 0;
    Window root,parent,*list=NULL,selected=0;unsigned int n=0;
    if(!XQueryTree(d,DefaultRootWindow(d),&root,&parent,&list,&n))return 0;
    for(unsigned int i=n;i>0;--i){
        Window w=list[i-1]; XWindowAttributes a;
        if(!XGetWindowAttributes(d,w,&a)||a.override_redirect||a.class!=InputOutput||a.map_state!=IsViewable)continue;
        if(x<a.x||y<a.y||x>=a.x+a.width||y>=a.y+a.height)continue;
        if(property(d,w,"_NET_WM_PID")==(Window)getpid())continue;
        if(geometry(d,w,r)){selected=w;break;}
    }
    if(list)XFree(list);
    return selected;
}
bool ox_advance(Id target,int x,int y,bool horizontal){
    int pt[2],r[4];
    if(!ox_cursor(pt)||ox_target(x,y,r)!=target||ox_target(pt[0],pt[1],r)!=target)return false;
    Display *d=display();int button=horizontal?7:5;
    bool ok=XTestFakeButtonEvent(d,button,True,0) && XTestFakeButtonEvent(d,button,False,0);
    XFlush(d);return ok;
}
bool ox_bounds(Id id,int *r){
    Display *d=display();return d && geometry(d,id,r);
}
void ox_show(Id id,bool visible){
    Display *d=display();if(!d)return;
    if(visible){XMapRaised(d,id);}else XUnmapWindow(d,id);
    XSync(d,False);
}
void ox_place(Id id,const int *r,bool overlay){
    Display *d=display();if(!d)return;
    XMoveResizeWindow(d,id,r[0],r[1],r[2],r[3]);
    XMapRaised(d,id);
    if(overlay)XSetInputFocus(d,id,RevertToPointerRoot,CurrentTime);
    XSync(d,False);
}
void ox_style(Id id,uint8_t alpha,bool pass){
    Display *d=display();if(!d)return;
    unsigned long opacity=alpha*0x01010101UL;
    XChangeProperty(d,id,XInternAtom(d,"_NET_WM_WINDOW_OPACITY",False),XA_CARDINAL,32,PropModeReplace,(unsigned char*)&opacity,1);
    if(pass)XShapeCombineRectangles(d,id,ShapeInput,0,0,NULL,0,ShapeSet,Unsorted);
    else XShapeCombineMask(d,id,ShapeInput,0,0,None,ShapeSet);
    XFlush(d);
}
bool ox_mask(const char *text,int size,int weight,uint8_t **out,int *w,int *h){
    PangoFontMap *map=pango_cairo_font_map_get_default();
    PangoContext *ctx=pango_font_map_create_context(map);
    PangoLayout *layout=pango_layout_new(ctx);
    PangoFontDescription *font=pango_font_description_from_string("Sans");
    pango_font_description_set_absolute_size(font,size*PANGO_SCALE);
    pango_font_description_set_weight(font,(PangoWeight)weight);
    pango_layout_set_font_description(layout,font);pango_layout_set_text(layout,text,-1);
    pango_layout_get_pixel_size(layout,w,h);
    *w+=2;*h+=2;
    bool ok=*w>2&&*h>2&&*w<=8192&&*h<=2048;
    if(ok){
        cairo_surface_t *surface=cairo_image_surface_create(CAIRO_FORMAT_A8,*w,*h);
        cairo_t *cr=cairo_create(surface);cairo_move_to(cr,1,1);pango_cairo_show_layout(cr,layout);
        cairo_surface_flush(surface);
        *out=malloc(*w * *h);
        ok=*out!=NULL && cairo_surface_status(surface)==CAIRO_STATUS_SUCCESS;
        if(ok){
            for(int j=0;j<*h;j++)memcpy(*out+j*(*w),cairo_image_surface_get_data(surface)+j*cairo_image_surface_get_stride(surface),*w);
        }else{free(*out);*out=NULL;}
        cairo_destroy(cr);cairo_surface_destroy(surface);
    }
    pango_font_description_free(font);g_object_unref(layout);g_object_unref(ctx);
    return ok;
}
bool ox_ocr(const uint8_t *rgba,int w,int h,Word callback,void *ctx){
    TessBaseAPI *api=TessBaseAPICreate();if(!api)return false;
    bool ok=TessBaseAPIInit3(api,NULL,"eng+chi_sim")==0;
    if(ok){
        TessBaseAPISetPageSegMode(api,h<80?PSM_SINGLE_LINE:PSM_AUTO);
        TessBaseAPISetImage(api,rgba,w,h,4,w*4); TessBaseAPISetSourceResolution(api,144);
        ok=TessBaseAPIRecognize(api,NULL)==0;
        TessResultIterator *it=ok?TessBaseAPIGetIterator(api):NULL;
        if(it){
            do{
                int x,y,r,b;
                const TessPageIterator *page=TessResultIteratorGetPageIteratorConst(it);
                char *word=TessResultIteratorGetUTF8Text(it,RIL_WORD);
                if(word && TessPageIteratorBoundingBox(page,RIL_WORD,&x,&y,&r,&b))callback(ctx,word,x,y,r-x,b-y);
                if(word)TessDeleteText(word);
            }while(TessResultIteratorNext(it,RIL_WORD));
            TessResultIteratorDelete(it);
        }
    }
    TessBaseAPIDelete(api);return ok;
}
int ox_secret(const char *id,const char *value,uint8_t *out,int capacity){
    static const SecretSchema schema={.name="io.github.kiko_love.OxPin",.flags=SECRET_SCHEMA_NONE,.attributes={{"profile",SECRET_SCHEMA_ATTRIBUTE_STRING},{NULL,0}}};
    GError *err=NULL;int rc=0;
    if(value){
        if(!secret_password_store_sync(&schema,SECRET_COLLECTION_DEFAULT,"OxPin",value,NULL,&err,"profile",id,NULL))rc=-1;
    }else if(out){
        gchar *key=secret_password_lookup_sync(&schema,NULL,&err,"profile",id,NULL);
        if(key){
            size_t len=strlen(key);if(len<(size_t)capacity){memcpy(out,key,len);rc=len;}else rc=-1;
            secret_password_free(key);
        }
    }else secret_password_clear_sync(&schema,NULL,&err,"profile",id,NULL);
    if(err){g_error_free(err);return -1;}return rc;
}
