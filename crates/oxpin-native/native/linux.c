// X11 primary desktop and native glyph/OCR adapters. Never capture an XWayland
// root: it does not contain the complete desktop and could produce a black image.
#include "host.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <X11/extensions/shape.h>
#include <X11/extensions/Xrandr.h>
#include <atspi/atspi.h>
#include <libportal/portal.h>
#include <X11/extensions/XTest.h>
#include <pango/pangocairo.h>
#include <libsecret/secret.h>
#include <tesseract/capi.h>
#include <unistd.h>
#include <stdio.h>

static bool wayland(void){
    const char *session=getenv("XDG_SESSION_TYPE");
    const char *name=getenv("WAYLAND_DISPLAY");
    return (session && !strcmp(session,"wayland")) || (name && *name);
}

// The portal owns this file. Never remove, rename or log its path. Request a
// screenshot only when the user triggers capture, not at application startup.
typedef struct { GMainLoop *loop; char *path; bool dismissed; } PortalReply;
static void received(GObject *source,GAsyncResult *result,gpointer data) {
    PortalReply *reply=data;
    GError *error=NULL;
    gchar *uri=xdp_portal_take_screenshot_finish(XDP_PORTAL(source),result,&error);
    if(error){
        reply->dismissed=g_error_matches(error,G_IO_ERROR,G_IO_ERROR_CANCELLED);
        if(getenv("OXPIN_METRICS"))fprintf(stderr,"[oxpin] screenshot portal %s (%d)\n",g_quark_to_string(error->domain),error->code);
        g_error_free(error);
    }
    if(uri) {
        reply->path=g_filename_from_uri(uri,NULL,NULL);
        g_free(uri);
    }
    g_main_loop_quit(reply->loop);
}
static gboolean expire_request(gpointer request) {
    g_cancellable_cancel(request);
    return G_SOURCE_REMOVE;
}
int ox_portal_path(char *path,int capacity) {
    GMainContext *context=g_main_context_new();
    g_main_context_push_thread_default(context);
    PortalReply reply={.loop=g_main_loop_new(context,FALSE)};
    XdpPortal *portal=xdp_portal_new();
    GCancellable *cancel=g_cancellable_new();
    GSource *timeout=g_timeout_source_new_seconds(90);
    g_source_set_callback(timeout,expire_request,cancel,NULL);
    g_source_attach(timeout,context);
    if(portal){
        // The compositor owns source selection and consent on each invocation.
        // Do not request a blanket grant for unsandboxed applications.
        xdp_portal_take_screenshot(portal,NULL,XDP_SCREENSHOT_FLAG_INTERACTIVE,cancel,received,&reply);
        g_main_loop_run(reply.loop);
        g_object_unref(portal);
    }
    g_source_destroy(timeout);
    g_source_unref(timeout);
    bool timed_out=g_cancellable_is_cancelled(cancel);
    g_object_unref(cancel);
    g_main_loop_unref(reply.loop);
    g_main_context_pop_thread_default(context);
    g_main_context_unref(context);
    bool ok=reply.path && strlen(reply.path)<(size_t)capacity;
    if(ok)strcpy(path,reply.path);
    g_free(reply.path);
    return ok ? 1 : (reply.dismissed && !timed_out ? 0 : -1);
}
static _Thread_local Display *connection;
static _Thread_local bool failed;
static int handle_error(Display *d,XErrorEvent *event) {
    (void)d;(void)event;
    // Windows may disappear during geometry queries.
    failed=true;return 0;
}
static Display *display(void) {
    if(wayland())return NULL;
    if(!connection) connection=XOpenDisplay(NULL);
    failed=false;return connection;
}
void ox_begin_capture(void) {}
int ox_monitors(int *rects,int capacity) {
    Display *d=display();
    int major=0,minor=0,n=0,count=0;
    if (!d || !XRRQueryVersion(d,&major,&minor) || (major==1 && minor<5))return 0;
    XRRMonitorInfo *monitors=XRRGetMonitors(d,DefaultRootWindow(d),True,&n);
    if (!monitors) return 0;
    for (int i=0;i<n && count<capacity;++i) {
        XRRMonitorInfo m=monitors[i];
        if (m.width<=0 || m.height<=0) continue;
        // RandR can retain the automatic root after a display is partitioned.
        // Drop only a fully tiled parent; keep other automatic outputs.
        if(m.automatic && n>1){
            int64_t covered=0;
            for(int j=0;j<n;j++){
                XRRMonitorInfo part=monitors[j];
                if(!part.automatic && part.x>=m.x && part.y>=m.y &&
                    part.x+part.width<=m.x+m.width && part.y+part.height<=m.y+m.height)
                    covered+=(int64_t)part.width*part.height;
            }
            if(covered==(int64_t)m.width*m.height)continue;
        }
        int *r=rects+4*count++;
        r[0]=m.x; r[1]=m.y; r[2]=m.width; r[3]=m.height;
    }
    XRRFreeMonitors(monitors);
    return count;
}
void ox_start(void){XInitThreads();XSetErrorHandler(handle_error);}
bool ox_display(int *r){
    Display *d=display(); if(!d)return false;
    int screen=DefaultScreen(d);
    r[0]=r[1]=0;r[2]=DisplayWidth(d,screen);r[3]=DisplayHeight(d,screen);
    return r[2]>0 && r[3]>0;
}
bool ox_capture(int x,int y,int w,int h,uint8_t *out){
    int r[4];if(wayland())return false;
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
    // Reparenting WMs expose decorations as root children. Prefer real client
    // windows so the hit test sees the correct application PID below our panel.
    Atom type; int fmt; unsigned long count,remaining; unsigned char *raw=NULL;
    if (XGetWindowProperty(d,DefaultRootWindow(d),XInternAtom(d,"_NET_CLIENT_LIST_STACKING",False),
            0,4096,False,XA_WINDOW,&type,&fmt,&count,&remaining,&raw)==Success &&
            type==XA_WINDOW && fmt==32 && raw && count) {
        list=(Window *)raw; n=(unsigned int)count;
    } else {
        if (raw) XFree(raw);
        if(!XQueryTree(d,DefaultRootWindow(d),&root,&parent,&list,&n))return 0;
    }
    for(unsigned int i=n;i>0;--i){
        Window w=list[i-1]; XWindowAttributes a;
        if(!XGetWindowAttributes(d,w,&a)||a.override_redirect||a.class!=InputOutput||a.map_state!=IsViewable)continue;
        if(property(d,w,"_NET_WM_PID")==(Window)getpid())continue;
        if(geometry(d,w,r) && x>=r[0] && y>=r[1] && x<r[0]+r[2] && y<r[1]+r[3]){
            selected=w;break;
        }
    }
    if(list)XFree(list);
    return selected;
}
// Access only geometry on the picker thread. No names, values or text cross the bus.
static bool hit_box(AtspiAccessible *node,int x,int y,int *box,AtspiCoordType coords) {
    AtspiComponent *component=atspi_accessible_get_component_iface(node);
    if(!component)return false;
    AtspiRect *r=atspi_component_get_extents(component,coords,NULL);
    g_object_unref(component);
    bool hit=r && r->width>0 && r->height>0 && r->x<=x && r->y<=y &&
             (int64_t)x-r->x<r->width && (int64_t)y-r->y<r->height;
    if(hit){box[0]=r->x;box[1]=r->y;box[2]=r->width;box[3]=r->height;}
    g_free(r);
    return hit;
}
static AtspiAccessible *child_at(AtspiAccessible *node,int x,int y,gint64 until,AtspiCoordType coords) {
    AtspiComponent *component=atspi_accessible_get_component_iface(node);
    AtspiAccessible *child=NULL;
    if(component){
        child=atspi_component_get_accessible_at_point(component,x,y,coords,NULL);
        g_object_unref(component);
    }
    if(child && child!=node)return child;
    if(child)g_object_unref(child);
    // Some toolkits implement extents but not GetAccessibleAtPoint.
    int count=atspi_accessible_get_child_count(node,NULL);
    for (int i=0;i<count && i<32 && g_get_monotonic_time()<until;i++){
        child=atspi_accessible_get_child_at_index(node,i,NULL);
        if(!child)continue;
        int r[4];
        if(child!=node && hit_box(child,x,y,r,coords))return child;
        g_object_unref(child);
    }
    return NULL;
}
static bool prepare_atspi(void) {
    static bool ready=false;
    if(!ready){
        if(atspi_init()>1)return 0;
        atspi_set_timeout(45,90);
        ready=true;
    }
    return true;
}
// Window-local AT-SPI geometry is available without a Wayland global
// position. Enumerate it only on the picker worker, with bounded IPC.
// Records are [parent index, x, y, width, height]. No text is requested.
static void outline(AtspiAccessible *node,int parent,int depth,gint64 until,
                    int *out,int limit,int *used) {
    if(depth>16 || *used>=limit || g_get_monotonic_time()>=until)return;
    AtspiStateSet *state=atspi_accessible_get_state_set(node);
    if(state){
        bool hidden=atspi_state_set_contains(state,ATSPI_STATE_ICONIFIED) ||
            !atspi_state_set_contains(state,ATSPI_STATE_SHOWING);
        g_object_unref(state);
        if(hidden)return;
    }
    AtspiComponent *component=atspi_accessible_get_component_iface(node);
    if(component){
        AtspiRect *r=atspi_component_get_extents(component,ATSPI_COORD_TYPE_WINDOW,NULL);
        g_object_unref(component);
        if(r && r->width>0 && r->width<=32768 && r->height>0 && r->height<=32768 &&
            r->x>=0 && r->x<=32768 && r->y>=0 && r->y<=32768) {
            int *item=out+5*(*used);
            item[0]=parent; item[1]=r->x; item[2]=r->y;
            item[3]=r->width; item[4]=r->height;
            parent=(*used)++;
        }
        g_free(r);
    }
    if(parent<0)return;
    int n=atspi_accessible_get_child_count(node,NULL);
    for(int i=0;i<n && i<48 && *used<limit && g_get_monotonic_time()<until;i++){
        AtspiAccessible *child=atspi_accessible_get_child_at_index(node,i,NULL);
        if(!child)continue;
        if(child!=node)outline(child,parent,depth+1,until,out,limit,used);
        g_object_unref(child);
    }
}
int ox_portal_tree(int *out,int capacity) {
    if(capacity<1 || !prepare_atspi())return 0;
    gint64 until=g_get_monotonic_time()+150000;
    AtspiAccessible *root=atspi_get_desktop(0);
    if(!root)return 0;
    int n=atspi_accessible_get_child_count(root,NULL),used=0;
    for(int i=n-1;i>=0 && used<capacity && g_get_monotonic_time()<until;i--){
        AtspiAccessible *app=atspi_accessible_get_child_at_index(root,i,NULL);
        if(!app)continue;
        if(atspi_accessible_get_process_id(app,NULL)!=(unsigned)getpid()){
            int frames=atspi_accessible_get_child_count(app,NULL);
            for(int j=frames-1;j>=0 && used<capacity && g_get_monotonic_time()<until;j--){
                AtspiAccessible *node=atspi_accessible_get_child_at_index(app,j,NULL);
                if(!node)continue;
                outline(node,-1,0,MIN(until,g_get_monotonic_time()+45000),out,MIN(capacity,used+192),&used);
                g_object_unref(node);
            }
        }
        g_object_unref(app);
    }
    g_object_unref(root);
    return used;
}
static int query_controls(unsigned long pid,int x,int y,int *rects,int capacity,AtspiCoordType coords) {
    if(!pid || capacity<1 || pid==(unsigned long)getpid() || !prepare_atspi())return 0;
    gint64 until=g_get_monotonic_time()+95000;
    AtspiAccessible *root=atspi_get_desktop(0);
    if(!root)return 0;
    int n=atspi_accessible_get_child_count(root,NULL),hits=0;
    for(int i=0;i<n && !hits && g_get_monotonic_time()<until;i++){
        AtspiAccessible *app=atspi_accessible_get_child_at_index(root,i,NULL);
        if(!app) continue;
        if(atspi_accessible_get_process_id(app,NULL)==pid){
            int frames=atspi_accessible_get_child_count(app,NULL);
            for(int j=frames-1;j>=0 && !hits && g_get_monotonic_time()<until;j--){
                AtspiAccessible *node=atspi_accessible_get_child_at_index(app,j,NULL);
                while(node && hits<capacity && g_get_monotonic_time()<until){
                    if(!hit_box(node,x,y,rects+hits*4,coords))break;
                    hits++;
                    AtspiAccessible *next=child_at(node,x,y,until,coords);
                    g_object_unref(node);
                    node=next;
                }
                if(node)g_object_unref(node);
            }
        }
        g_object_unref(app);
    }
    g_object_unref(root);
    return hits;
}
int ox_controls(int x,int y,Id window,int *rects,int capacity) {
    Display *d=display();
    if(!window || !d)return 0;
    return query_controls(property(d,window,"_NET_WM_PID"),x,y,rects,capacity,ATSPI_COORD_TYPE_SCREEN);
}
int ox_window_controls(uint32_t pid,int x,int y,int *rects,int capacity) {
    return query_controls(pid,x,y,rects,capacity,ATSPI_COORD_TYPE_WINDOW);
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
bool ox_ocr(const uint8_t *rgba,int w,int h,bool table,Word callback,void *ctx){
    TessBaseAPI *api=TessBaseAPICreate();if(!api)return false;
    // Short Chinese headers next to Latin codes can look like English
    // fragments. Prefer the Chinese model for ruled grids only.
    bool ok=TessBaseAPIInit3(api,NULL,table?"chi_sim+eng":"eng+chi_sim")==0;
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
