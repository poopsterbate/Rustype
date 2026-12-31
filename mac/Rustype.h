#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef struct Session Session;
typedef struct {
    const char *reading, *hint, *items[5];
    uint32_t count, selected, page, pages, english, unnumbered;
} Page;
Session *rt_create(void);
void rt_free(Session *);
void rt_reset(Session *);
void rt_config(Session *,bool,bool,bool,bool);
bool rt_key(Session *,uint32_t,const char **,const char **);
void rt_finish(Session *,bool);
void rt_view(Session *,Page *);
