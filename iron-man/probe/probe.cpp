// Read-only loader interoperability probe. No native calls, patches or asset loads.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <tlhelp32.h>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <initializer_list>
#include <string>

static HMODULE self;
static LONG started;
static std::filesystem::path reportPath() {
    wchar_t path[32768]{};
    DWORD n=GetModuleFileNameW(self,path,32768);
    if(!n||n>=32768) return {};
    return std::filesystem::path(path).parent_path()/L"REZ-Iron-Man-Compatibility.txt";
}
static std::string utf8(const wchar_t* value) {
    int n=WideCharToMultiByte(CP_UTF8,0,value,-1,nullptr,0,nullptr,nullptr);
    if(n<=1) return {};
    std::string text(static_cast<size_t>(n),'\0');
    WideCharToMultiByte(CP_UTF8,0,value,-1,text.data(),n,nullptr,nullptr);
    text.pop_back(); return text;
}
static void moduleInfo(std::ofstream& out,const wchar_t* name) {
    HMODULE m=nullptr;
    const BOOL found=GetModuleHandleExW(0,name,&m);
    out<<utf8(name)<<"_loaded="<<(found?"yes":"no")<<"\n";
    if(!found) return;
    if(_wcsicmp(name,L"vicerpf_mods.dll")==0) {
        FARPROC address=GetProcAddress(m,"vicerpf_stream_files");
        out<<"stream_export_present="<<(address?"yes":"no")<<"\n";
        if(address) {
            using Count=std::uint32_t(*)(void*,std::uint32_t);
            Count count=nullptr;
            static_assert(sizeof count==sizeof address,"x64 function pointer");
            std::memcpy(&count,&address,sizeof count);
            // Documented count-only query: no output record/ABI layout is read.
            out<<"registered_stream_files="<<count(nullptr,0)<<"\n";
        }
    }
    FreeLibrary(m);
}
static DWORD snapshotImpl(unsigned sample,bool append) {
    const auto path=reportPath();
    if(path.empty()) return ERROR_PATH_NOT_FOUND;
    std::ofstream out(path,append?std::ios::app:std::ios::trunc);
    if(!out) return ERROR_ACCESS_DENIED;
    if(!append) out<<"REZ IRON MAN COMPATIBILITY PROBE 2\n"
        "probe_only=yes\nsuit_installed=no\nassets_loaded_by_probe=0\n"
        "This checks loader availability only, not suit rendering or compatibility.\n";
    SYSTEMTIME t{}; GetSystemTime(&t);
    out<<"\nsample="<<sample<<" utc="<<t.wYear<<"-"<<t.wMonth<<"-"<<t.wDay
        <<"T"<<t.wHour<<":"<<t.wMinute<<":"<<t.wSecond<<"Z\n";
    for(const auto* name:{L"ViceHook.dll",L"vicerpf_mods.dll",L"xinput1_4.dll",L"dinput8.dll"})
        moduleInfo(out,name);
    out<<"relevant_module_names:\n";
    HANDLE h=CreateToolhelp32Snapshot(TH32CS_SNAPMODULE,GetCurrentProcessId());
    if(h!=INVALID_HANDLE_VALUE) {
        MODULEENTRY32W e{};e.dwSize=sizeof e;
        if(Module32FirstW(h,&e)) do {
            std::wstring name=e.szModule;
            for(auto& c:name) if(c>=L'A'&&c<=L'Z') c=static_cast<wchar_t>(c+32);
            if(name.find(L"vice")!=std::wstring::npos||name.find(L"opensix")!=std::wstring::npos||
               name.find(L"rez")!=std::wstring::npos||name.find(L"bogdy")!=std::wstring::npos||
               name.find(L"vi_radio")!=std::wstring::npos)
                out<<"  "<<utf8(e.szModule)<<"\n";
        } while(Module32NextW(h,&e));
        CloseHandle(h);
    }
    out<<"sample_complete=yes\n";out.flush();
    return out.good()?ERROR_SUCCESS:ERROR_WRITE_FAULT;
}
static DWORD snapshot(unsigned sample,bool append) noexcept {
    try { return snapshotImpl(sample,append); }
    catch(...) { return ERROR_UNHANDLED_EXCEPTION; }
}
static void diagnostic(const char* stage, DWORD error) noexcept {
    char line[160]{};
    std::snprintf(line,sizeof(line),"REZ Iron Man probe: %s (code %lu)\n",stage,error);
    OutputDebugStringA(line);
    try {
        const auto path=reportPath();
        if(!path.empty()) {
            std::ofstream beside(path.parent_path()/L"REZ-Iron-Man-Startup.log",std::ios::app);
            if(beside && (beside<<line).flush()) return;
        }
        wchar_t temp[32768]{};
        const DWORD n=GetTempPathW(32768,temp);
        if(n && n<32768) {
            std::ofstream fallback(std::filesystem::path(temp)/L"REZ-Iron-Man-Startup.log",std::ios::app);
            fallback<<line;
        }
    } catch(...) {}
}
static DWORD WINAPI worker(void* held) {
    diagnostic("worker started",ERROR_SUCCESS);
    Sleep(1000); diagnostic("sample 1",snapshot(1,false));
    Sleep(4000); diagnostic("sample 2",snapshot(2,true));
    Sleep(10000); diagnostic("sample 3",snapshot(3,true));
    FreeLibraryAndExitThread(static_cast<HMODULE>(held),0);
}
extern "C" __declspec(dllexport) DWORD ReZProbeRunNow() { return snapshot(0,false); }
extern "C" __declspec(dllexport) void ViceHookOnLoad() {
    if(InterlockedCompareExchange(&started,1,0)!=0) return;
    // Hold a module reference until the worker exits, including on loaders
    // that release their own reference during a reload.
    HMODULE held=nullptr;
    if(!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                          reinterpret_cast<LPCWSTR>(&started),&held)) {
        OutputDebugStringA("REZ Iron Man probe: could not retain module\n");
        InterlockedExchange(&started,0);
        return;
    }
    HANDLE thread=CreateThread(nullptr,0,worker,held,0,nullptr);
    if(thread) CloseHandle(thread);
    else {
        OutputDebugStringA("REZ Iron Man probe: could not create worker\n");
        FreeLibrary(held);
        InterlockedExchange(&started,0);
    }
}
BOOL WINAPI DllMain(HINSTANCE module,DWORD reason,LPVOID) {
    if(reason==DLL_PROCESS_ATTACH) {
        self=module;
        // Queue only. Windows starts the worker after DLL initialization.
        // Report I/O and module enumeration run outside the loader lock.
        ViceHookOnLoad();
    }
    return TRUE;
}
