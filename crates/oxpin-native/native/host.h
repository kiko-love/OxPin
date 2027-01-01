#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <stdbool.h>
typedef intptr_t Id;
typedef void (*Word)(void *, const char *, int, int, int, int);
void ox_start(void);
#ifdef __linux__
int ox_window_controls(uint32_t pid,int x,int y,int *rects,int capacity);
// >0 file selected, 0 dismissed, <0 error or timeout.
int ox_portal_path(char *path,int capacity);
#endif
#ifdef __APPLE__
float ox_density(void);
#endif
void ox_begin_capture(void);
bool ox_display(int *bounds);
int ox_monitors(int *rects, int capacity);
int ox_controls(int x, int y, Id window, int *rects, int capacity);
bool ox_capture(int x, int y, int w, int h, unsigned char *pixels);
bool ox_cursor(int *point);
uint32_t ox_epoch(void);
Id ox_target(int x, int y, int *bounds);
bool ox_advance(Id target, int x, int y, bool horizontal);
bool ox_bounds(Id id, int *r);
void ox_show(Id id, bool visible);
void ox_place(Id id, const int *rect, bool overlay);
void ox_style(Id id, uint8_t alpha, bool pass);
bool ox_mask(const char *text, int size, int weight, uint8_t **out, int *w, int *h);
bool ox_ocr(const uint8_t *rgba, int width, int height, bool table, Word callback, void *context);
int ox_secret(const char *id, const char *value, uint8_t *out, int capacity);
bool ox_foreground(char *name, int capacity);
