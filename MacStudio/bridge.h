#pragma once
#include <stddef.h>
// Called only on the serial I/O queue. The returned line is owned by the caller.
typedef struct { int tx,rx; char pending[262145]; size_t used; } HFBridge;
#define HF_NEW { .tx=-1, .rx=-1 }
void hf_close(HFBridge *b);
char *hf_exchange(HFBridge *b, const char *request, int (*matches)(const char *,long),long id);
