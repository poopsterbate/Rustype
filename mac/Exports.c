#include "Rustype.h"
#include <CoreFoundation/CoreFoundation.h>

extern void *rt_map(const char *);
extern void rt_unmap(void *);
extern Session *rt_create(void);
extern void rt_free(Session *);
extern bool rt_idle(const Session *);
extern bool rt_learning(const Session *);
extern void rt_reset(Session *);
extern void rt_config(Session *,bool,bool,bool,bool);
extern bool rt_key(Session *,uint32_t,const char **,const char **);
extern void rt_finish(Session *,bool);
extern void rt_view(Session *,Page *);

extern void rt_pack(Session *,uint32_t);

// Extend configuration without changing the live V1 server ABI.
static void configure(Session *s,bool automatic,bool words,bool emoji,bool manual) {
    CFIndex pack=CFPreferencesGetAppIntegerValue(CFSTR("Pack"),CFSTR("io.github.poopsterbate.Rustype"),NULL);
    rt_pack(s,(uint32_t)pack);
    rt_config(s,automatic,words,emoji,manual);
}

const RTApi *RustypeEngineV1(void) {
    static const RTApi api = {
        sizeof(RTApi), RT_VERSION, rt_map, rt_unmap, rt_create, rt_free,
        rt_idle, rt_learning, rt_reset, configure, rt_key, rt_finish, rt_view
    };
    return &api;
}
