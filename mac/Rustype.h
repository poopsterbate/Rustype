#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef struct Session Session;
typedef struct {
    const char *reading, *hint, *items[5];
    uint32_t count, selected, page, pages, english, unnumbered;
} Page;
// V1 is immutable. A future incompatible bridge must use a different
// entry point. No Rust allocation is ever passed to another generation.
typedef struct {
    uint32_t size;
    const char *version;
    void *(*map)(const char *);
    void (*unmap)(void *);
    Session *(*create)(void);
    void (*release)(Session *);
    bool (*idle)(const Session *);
    bool (*learning)(const Session *);
    void (*reset)(Session *);
    void (*config)(Session *,bool,bool,bool,bool);
    bool (*key)(Session *,uint32_t,const char **,const char **);
    void (*finish)(Session *,bool);
    void (*view)(Session *,Page *);
} RTApi;
const RTApi *RustypeEngineV1(void);
