#include "bridge.h"
#include <netinet/in.h>
#include <sys/socket.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <time.h>

#ifndef HF_PORT
#define HF_PORT 50650
#endif
static long long millis(void){
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC,&now);
    return (long long)now.tv_sec*1000+now.tv_nsec/1000000;
}
void hf_close(HFBridge *b){
    if(b->tx>=0)close(b->tx);
    if(b->rx>=0)close(b->rx);
    b->tx=b->rx=-1; b->used=0;
}
static int connectLocal(int port){
    int fd=socket(AF_INET,SOCK_STREAM,0);
    if(fd<0)return -1;
    struct sockaddr_in a={.sin_family=AF_INET,.sin_port=htons(port),.sin_addr={htonl(INADDR_LOOPBACK)}};
    int one=1;
#ifdef __APPLE__
    a.sin_len=sizeof a;
    setsockopt(fd,SOL_SOCKET,SO_NOSIGPIPE,&one,sizeof one);
#endif
    struct timeval timeout={.tv_sec=2};
    setsockopt(fd,SOL_SOCKET,SO_SNDTIMEO,&timeout,sizeof timeout);
    setsockopt(fd,IPPROTO_TCP,TCP_NODELAY,&one,sizeof one);
    if(connect(fd,(struct sockaddr *)&a,sizeof a)<0){close(fd);return -1;}
    return fd;
}
static char *line(HFBridge *b,long long deadline){
    for(;;){
        char *sep=memchr(b->pending,'\n',b->used);
        if(sep){
            size_t n=sep-b->pending;
            if(memchr(b->pending,0,n))return NULL;
            char *s=strndup(b->pending,n);
            b->used-=n+1;
            memmove(b->pending,sep+1,b->used);
            return s;
        }
        long long left=deadline-millis();
        if(left<=0||b->used==sizeof b->pending)return NULL;
        struct pollfd p={.fd=b->rx,.events=POLLIN};
        if(poll(&p,1,(int)left)<=0)return NULL;
        ssize_t n=read(b->rx,b->pending+b->used,sizeof b->pending-b->used);
        if(n<=0)return NULL;
        b->used+=(size_t)n;
    }
}
char *hf_exchange(HFBridge *b,const char *request,int (*matches)(const char *,long),long id){
    if(!request || strlen(request)>65535 || strchr(request,'\n'))return NULL;
    if(b->tx<0)b->tx=connectLocal(HF_PORT);
    if(b->rx<0)b->rx=connectLocal(HF_PORT+1);
    if(b->tx<0||b->rx<0)goto fail;
    size_t n=strlen(request);
    char *buf=malloc(n+2);
    if(!buf)goto fail;
    memcpy(buf,request,n);buf[n++]='\n';
    size_t off=0;
    while(off<n){
        ssize_t w=write(b->tx,buf+off,n-off);
        if(w<=0){free(buf);goto fail;}
        off+=(size_t)w;
    }
    free(buf);
    long long deadline=millis()+5000;
    for(int i=0;i<1024;i++){
        char *s=line(b,deadline);
        if(!s)break;
        if(matches(s,id))return s;
        free(s);
    }
fail:
    hf_close(b);
    return NULL;
}
