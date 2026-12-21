#include <windows.h>
#include <array>
#include "view.hpp"

namespace {
using namespace pd;
constexpr wchar_t className[]=L"PumpDump.Terminal.v1";
LRESULT CALLBACK procedure(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp){
    if(msg==WM_ERASEBKGND)return 1;
    if(msg==WM_PAINT){
        PD_DEV_ONLY(auto begin=dev::Clock::now();double wait=0;bool measured=false;)
        PAINTSTRUCT ps;
        HDC dc=BeginPaint(hwnd,&ps);
        auto a=reinterpret_cast<App*>(GetWindowLongPtrW(hwnd,GWLP_USERDATA));
        if(a){
            RECT rc;GetClientRect(hwnd,&rc);
            Bitmap canvas(360,720);
            {
                Graphics g(&canvas);
                PD_DEV_ONLY(auto beforeLock=dev::Clock::now();)
                std::lock_guard guard(a->feed.lock);
                PD_DEV_ONLY(wait=dev::ms(beforeLock);measured=a->feed.active;)
                if(a->feed.active)View{g}.draw(*a);
            }
            Graphics target(dc);
            target.SetInterpolationMode(InterpolationModeHighQualityBicubic);
            target.DrawImage(&canvas,0,0,int(rc.right),int(rc.bottom));
        }
        EndPaint(hwnd,&ps);
        PD_DEV_ONLY(if(measured)dev::frames.add(begin,wait);)
        return 0;
    }
    return DefWindowProcW(hwnd,msg,wp,lp);
}

DWORD WINAPI launch(void* module){
    try{
        PD_DEV_ONLY(dev::start();)
        ULONG_PTR cookie;
        GdiplusStartupInput input;
        if(GdiplusStartup(&cookie,&input,nullptr)!=Ok)return 1;
        WNDCLASSW cls{};
        cls.lpfnWndProc=procedure;cls.hInstance=static_cast<HINSTANCE>(module);cls.lpszClassName=className;
        if(!RegisterClassW(&cls))return 2;
        HWND overlay=CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|WS_EX_TOPMOST|WS_EX_LAYERED|WS_EX_TRANSPARENT,
            className,L"Pump Dump",WS_POPUP,0,0,360,720,nullptr,nullptr,cls.hInstance,nullptr);
        if(!overlay){PD_LOG("overlay.create_failed error=%lu",GetLastError());return 3;}
        SetLayeredWindowAttributes(overlay,0,255,LWA_ALPHA);
        auto a=new App;
        SetWindowLongPtrW(overlay,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(a));
        wchar_t base[32768];
        DWORD n=GetEnvironmentVariableW(L"LOCALAPPDATA",base,32768);
        if(n&&n<32768&&std::filesystem::path(base).is_absolute()){
            auto dir=std::filesystem::path(base)/L"PumpDump";
            std::error_code ec;
            std::filesystem::create_directories(dir,ec);
            if(ec)a->locked=true;
            else a->load(dir/L"paper.json");
        }else a->locked=true;
        PD_LOG("storage.init locked=%d",int(a->locked));
        std::thread([a]{a->feed.run();}).detach();
        std::thread([a]{a->feed.images();}).detach();
        bool opened=false;
        bool pressed[256]{};
        Ms paint=0;
        int oldW=0;
        for(;;){
            MSG msg;
            while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){
                TranslateMessage(&msg);DispatchMessageW(&msg);
            }
            HWND game=GetForegroundWindow();
            DWORD pid=0;GetWindowThreadProcessId(game,&pid);
            RECT rect{};
            bool front=pid==GetCurrentProcessId()&&GetClientRect(game,&rect)&&rect.bottom>320&&!IsIconic(game);
            bool visible=false;
            {
                std::lock_guard guard(a->feed.lock);
                a->visible(front&&opened);
                for(int k:{VK_F7,VK_LEFT,VK_RIGHT,VK_UP,VK_DOWN,VK_RETURN,VK_BACK,VK_ESCAPE}){
                    bool down=(GetAsyncKeyState(k)&0x8000)!=0;
                    if(front&&down&&!pressed[k]){
                        if(k==VK_F7)a->visible(opened=!opened);
                        else if(a->feed.active){
                            PD_DEV_ONLY(auto started=dev::Clock::now();)
                            a->key(k);opened=a->feed.active;
                            PD_LOG("control vk=%d tab=%d detail=%d row=%d ms=%.2f",k,a->tab,int(a->detail),a->tab==2?a->profileRow:a->index,dev::ms(started));
                        }
                        paint=0;
                    }
                    pressed[k]=down;
                }
                visible=front&&a->feed.active;
                if(visible)a->finish();
            }
            if(visible&&now()>=paint){
                POINT p{rect.right,0};ClientToScreen(game,&p);
                int h=std::min(900,int(rect.bottom)-24);
                int w=h/2;
                if(oldW!=w){SetWindowRgn(overlay,CreateRoundRectRgn(0,0,w+1,h+1,w/6,w/6),TRUE);oldW=w;}
                SetWindowPos(overlay,HWND_TOPMOST,p.x-w-24,p.y+(rect.bottom-h)/2,w,h,SWP_NOACTIVATE|SWP_SHOWWINDOW);
                InvalidateRect(overlay,nullptr,FALSE);paint=now()+100;
            }else if(!visible&&IsWindowVisible(overlay))ShowWindow(overlay,SW_HIDE);
            Sleep(front?16:100);
        }
    }catch(...){PD_LOG("launch.exception");return 4;}
}
}
extern "C" BOOL WINAPI DllMain(HINSTANCE dll,DWORD reason,LPVOID){
    if(reason==DLL_PROCESS_ATTACH){
        HANDLE worker=CreateThread(nullptr,0,launch,dll,0,nullptr);
        if(!worker)return FALSE;
        CloseHandle(worker);
    }
    return TRUE;
}
