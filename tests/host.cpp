#include <windows.h>
#include <cstdio>
int main(){
 if(!LoadLibraryW(L"build/PumpDump.dll")){printf("Load failed %lu\n",GetLastError());return 1;}
 for(int i=0;i<60;i++){
    Sleep(50);
    HWND h=FindWindowW(L"PumpDump.Terminal.v1",nullptr);
    DWORD pid=0;GetWindowThreadProcessId(h,&pid);
    if(pid==GetCurrentProcessId()){puts("DLL loaded, overlay created");return 0;}
 }
 puts("Overlay not found");return 2;
}
