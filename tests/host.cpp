#include <windows.h>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <string>
int main(int argc,char**){
    namespace fs=std::filesystem;
    bool dev=argc>1;
    auto root=fs::absolute("build")/("test-"+std::to_string(GetCurrentProcessId())+"-"+std::to_string(GetTickCount64()));
    if(!SetEnvironmentVariableW(L"LOCALAPPDATA",root.c_str()))return 3;
    if(!LoadLibraryW(dev?L"build/PumpDump.dev.dll":L"build/PumpDump.dll")){
        printf("Load failed %lu\n",GetLastError());return 1;
    }
    for(int i=0;i<60;i++){
        Sleep(50);
        HWND h=FindWindowW(L"PumpDump.Terminal.v1",nullptr);
        DWORD pid=0;GetWindowThreadProcessId(h,&pid);
        if(pid!=GetCurrentProcessId())continue;
        Sleep(800);
        auto file=root/"PumpDump"/"PumpDump.dev.log";
        if(fs::exists(file)!=dev)return 4;
        if(dev){
            std::ifstream in(file);
            std::string data((std::istreambuf_iterator<char>(in)),{});
            if(data.find("dev.start")==std::string::npos||data.find("storage.init")==std::string::npos)return 5;
            puts(data.c_str());
        }
        puts(dev?"Dev DLL created log":"Release DLL created no log");
        return 0;
    }
    puts("Overlay not found");return 2;
}
