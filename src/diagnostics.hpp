#pragma once
#ifndef PD_DEV
#define PD_LOG(...) ((void)0)
#define PD_DEV_ONLY(...)
#else
#include <windows.h>
#include <array>
#include <algorithm>
#include <chrono>
#include <mutex>
#include <cstdio>
#include <filesystem>
#include <thread>
#include <atomic>

namespace pd::dev {
using Clock=std::chrono::steady_clock;
inline double ms(Clock::time_point start){
    return std::chrono::duration<double,std::milli>(Clock::now()-start).count();
}
// Only the writer touches the log file. Drop events instead of blocking the UI.
struct Queue {
    std::mutex lock;
    using Line=std::array<char,320>;
    std::array<Line,128> lines{};
    size_t count=0;
    std::atomic<unsigned> lost{0};
};
inline Queue* queue=nullptr;
template<class... Args> void log(const char* fmt,Args... args) noexcept {
    if(!queue)return;
    std::unique_lock lock(queue->lock,std::try_to_lock);
    if(!lock||queue->count==queue->lines.size()){++queue->lost;return;}
    auto& line=queue->lines[queue->count++];
    SYSTEMTIME t;GetSystemTime(&t);
    int n=snprintf(line.data(),line.size(),"%04u-%02u-%02uT%02u:%02u:%02u.%03uZ pid=%lu ",
        t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond,t.wMilliseconds,GetCurrentProcessId());
    if(n<=0||size_t(n)>=line.size())return;
    if constexpr(sizeof...(args)==0)snprintf(line.data()+n,line.size()-n,"%s",fmt);
    else snprintf(line.data()+n,line.size()-n,fmt,args...);
}
inline void writer(std::filesystem::path dir) noexcept {
    try{
        auto file=dir/L"PumpDump.dev.log",prev=dir/L"PumpDump.dev.previous.log";
        std::array<Queue::Line,128> batch{};
        for(;;){
            Sleep(250);
            size_t count;
            {
                std::lock_guard lock(queue->lock);
                count=queue->count;
                std::copy_n(queue->lines.begin(),count,batch.begin());
                queue->count=0;
            }
            if(!count)continue;
            std::error_code ec;
            std::filesystem::create_directories(dir,ec);
            auto bytes=std::filesystem::file_size(file,ec);
            if(!ec&&bytes>=2*1024*1024&&!MoveFileExW(file.c_str(),prev.c_str(),MOVEFILE_REPLACE_EXISTING)){
                queue->lost+=unsigned(count);continue;
            }
            auto out=_wfopen(file.c_str(),L"ab");
            if(!out){queue->lost+=unsigned(count);continue;}
            unsigned dropped=queue->lost.exchange(0);
            if(dropped)fprintf(out,"dropped=%u\n",dropped);
            for(size_t i=0;i<count;i++)fprintf(out,"%s\n",batch[i].data());
            fclose(out);
        }
    }catch(...){}
}
inline void start() noexcept {
    try{
        wchar_t base[32768];
        DWORD n=GetEnvironmentVariableW(L"LOCALAPPDATA",base,32768);
        if(!n||n>=32768)return;
        auto dir=std::filesystem::path(base)/L"PumpDump";
        if(!dir.is_absolute())return;
        queue=new Queue;
        std::thread(writer,dir).detach();
        log("dev.start build=%s %s",__DATE__,__TIME__);
    }catch(...){}
}
struct Frames {
    std::array<double,128> samples{};
    size_t count=0;
    double sum=0,waitMax=0,gapMax=0;
    Clock::time_point previous{},start{};
    void add(Clock::time_point begin,double wait){
        if(!count)start=begin;
        if(previous!=Clock::time_point{})gapMax=std::max(gapMax,std::chrono::duration<double,std::milli>(begin-previous).count());
        previous=begin;
        waitMax=std::max(waitMax,wait);
        double value=ms(begin);
        samples[count++]=value;sum+=value;
        if(value>33)log("paint.slow ms=%.2f lock_ms=%.2f",value,wait);
        if(count==samples.size()||ms(start)>=5000)flush();
    }
    void flush(){
        if(!count)return;
        std::sort(samples.begin(),samples.begin()+count);
        log("paint.summary frames=%zu avg_ms=%.2f p95_ms=%.2f max_ms=%.2f lock_max_ms=%.2f gap_max_ms=%.2f gdi=%lu",
            count,sum/count,samples[(count*95-1)/100],samples[count-1],waitMax,gapMax,GetGuiResources(GetCurrentProcess(),GR_GDIOBJECTS));
        count=0;sum=waitMax=gapMax=0;
    }
};
inline Frames frames;
struct HttpTrace{
    const wchar_t* host;
    Clock::time_point begin=Clock::now();
    DWORD status=0;
    size_t bytes=0;
    bool complete=false;
    ~HttpTrace(){log("http host=%ls status=%lu complete=%d bytes=%zu ms=%.2f",host,status,int(complete),bytes,ms(begin));}
};
}
#define PD_LOG(...) ::pd::dev::log(__VA_ARGS__)
#define PD_DEV_ONLY(...) __VA_ARGS__
#endif
