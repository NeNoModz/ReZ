#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstring>
#include <fstream>
#include <iterator>
#include <string>
#include <cstdio>
template<class T> T function(HMODULE module,const char* name) {
    auto address=GetProcAddress(module,name);T f=nullptr;
    static_assert(sizeof f==sizeof address,"x64");std::memcpy(&f,&address,sizeof f);return f;
}
static std::string report() {
    std::ifstream in("REZ-Iron-Man-Compatibility.txt");
    return {std::istreambuf_iterator<char>(in),std::istreambuf_iterator<char>()};
}
int main() {
    HMODULE probe=LoadLibraryW(L"REZ_IronMan_Compatibility.asi");if(!probe)return 1;
    auto run=function<DWORD(*)()>(probe,"ReZProbeRunNow");if(!run||run())return 2;
    if(report().find("vicerpf_mods.dll_loaded=no")==std::string::npos)return 3;
    HMODULE mock=LoadLibraryW(L"vicerpf_mods.dll");if(!mock)return 4;
    if(run()||report().find("registered_stream_files=2")==std::string::npos)return 5;
    auto start=function<void(*)()>(probe,"ViceHookOnLoad");if(!start)return 6;
    FreeLibrary(probe); // attachment must schedule and retain the worker without a callback
    Sleep(16500);
    const auto text=report();
    if(text.find("sample=3")==std::string::npos||text.find("registered_stream_files=2")==std::string::npos)return 7;
    std::ifstream diagnostics("REZ-Iron-Man-Startup.log");
    const std::string startup{std::istreambuf_iterator<char>(diagnostics),std::istreambuf_iterator<char>()};
    if(startup.find("worker started (code 0)")==std::string::npos ||
       startup.find("sample 3 (code 0)")==std::string::npos)return 8;
    FreeLibrary(mock);
    std::puts("REZ_PROBE_OK: absent/present interface, count ABI, reload lifetime, final report");
    return 0;
}
