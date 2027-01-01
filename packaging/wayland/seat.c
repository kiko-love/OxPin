// Input only for the virtual KWin compositor in the GitHub desktop lab.
#include <wayland-client.h>
#include "seat.h"
#include <linux/input-event-codes.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
static struct org_kde_kwin_fake_input *seat;
static void add(void *p,struct wl_registry *r,uint32_t id,const char *name,uint32_t version){
    if(!strcmp(name,org_kde_kwin_fake_input_interface.name) && version>=4)
        seat=wl_registry_bind(r,id,&org_kde_kwin_fake_input_interface,4);
}
static void removed(void *p,struct wl_registry *r,uint32_t id){}
static const struct wl_registry_listener globals={add,removed};
static int matches(const char *key,const char *value) {
    const char *actual=getenv(key);
    return actual && !strcmp(actual,value);
}
int main(void) {
    if(!matches("LAB_RUNNER","github-hosted") || !matches("GITHUB_REPOSITORY","kiko-love/OxPin") ||
       !matches("GITHUB_REF","refs/heads/preview/desktop-platforms") || !matches("WAYLAND_DISPLAY","wayland-lab"))return 1;
    struct wl_display *d=wl_display_connect(NULL);
    if(!d)return 2;
    struct wl_registry *r=wl_display_get_registry(d);
    wl_registry_add_listener(r,&globals,NULL);
    if(wl_display_roundtrip(d)<0 || !seat)return 3;
    org_kde_kwin_fake_input_authenticate(seat,"OxPin CI","Test a virtual desktop");
    if(wl_display_roundtrip(d)<0)return 4;
    char line[64];
    while(fgets(line,sizeof(line),stdin)){
        int x,y;
        if(sscanf(line,"move %d %d",&x,&y)==2)
            org_kde_kwin_fake_input_pointer_motion_absolute(seat,wl_fixed_from_int(x),wl_fixed_from_int(y));
        else if(sscanf(line,"button %d",&x)==1)
            org_kde_kwin_fake_input_button(seat,BTN_LEFT,x);
        else if(sscanf(line,"key %d %d",&x,&y)==2)
            org_kde_kwin_fake_input_keyboard_key(seat,x,y);
        else return 5;
        if(wl_display_roundtrip(d)<0)return 6;
    }
    wl_display_disconnect(d);
}
