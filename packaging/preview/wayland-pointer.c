// Create a real seat on the two-output headless CI compositor. No host devices.
#include <wayland-client.h>
#include "pointer.h"
#include <linux/input-event-codes.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <time.h>

static struct zwlr_virtual_pointer_manager_v1 *manager;
static void add(void *data, struct wl_registry *registry, uint32_t id, const char *kind, uint32_t version){
    if (!strcmp(kind,zwlr_virtual_pointer_manager_v1_interface.name))
        manager=wl_registry_bind(registry,id,&zwlr_virtual_pointer_manager_v1_interface,1);
}
static void remove_global(void *data, struct wl_registry *registry, uint32_t id) {}
static const struct wl_registry_listener globals={add,remove_global};
static int match(const char *key,const char *value) {
    const char *actual=getenv(key);
    return actual && !strcmp(actual,value);
}
int main(void) {
    if(!match("LAB_RUNNER","github-hosted") || !match("GITHUB_REPOSITORY","kiko-love/OxPin") ||
       !match("GITHUB_REF","refs/heads/preview/desktop-platforms") || !match("WLR_BACKENDS","headless"))return 1;
    struct wl_display *d=wl_display_connect(NULL);
    if(!d)return 2;
    struct wl_registry *r=wl_display_get_registry(d);
    wl_registry_add_listener(r,&globals,NULL);
    if(wl_display_roundtrip(d)<0 || !manager)return 3;
    struct zwlr_virtual_pointer_v1 *p=zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager,NULL);
    if(wl_display_roundtrip(d)<0)return 4;
    char line[64];
    while(fgets(line,sizeof(line),stdin)) {
        struct timespec now;
        clock_gettime(CLOCK_MONOTONIC,&now);
        uint32_t ms=now.tv_sec*1000+now.tv_nsec/1000000;
        unsigned x,y;
        if(sscanf(line,"set %u %u",&x,&y)==2)
            zwlr_virtual_pointer_v1_motion_absolute(p,ms,x,y,2720,900);
        else if(!strncmp(line,"press ",6) || !strncmp(line,"release ",8))
            zwlr_virtual_pointer_v1_button(p,ms,BTN_LEFT,line[0]=='p');
        else return 5;
        zwlr_virtual_pointer_v1_frame(p);
        if(wl_display_roundtrip(d)<0)return 6;
    }
    wl_display_disconnect(d);
}
