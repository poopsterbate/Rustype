// Check the OS before starting the CLR. An unsupported PC may not even have .NET.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <shellapi.h>
#include <oleauto.h>
#include <versionhelpers.h>
#pragma warning(push)
#pragma warning(disable:4192) // COM types already provided by the Windows SDK
#import "mscoree.tlb" raw_interfaces_only
#pragma warning(pop)
#import "mscorlib.tlb" raw_interfaces_only rename("ReportEvent","ClrReportEvent") rename("or","ClrOr") rename("GetObject","ClrGetObject") rename("CopyFile","ClrCopyFile")

enum class Support { Ok, Windows, Framework };
constexpr Support Check(bool windows, DWORD release) {
    return !windows ? Support::Windows : release < 528040 ? Support::Framework : Support::Ok;
}
static_assert(Check(false, 0)==Support::Windows && Check(false, 533509)==Support::Windows);
static_assert(Check(true, 528039)==Support::Framework && Check(true, 528040)==Support::Ok);

static bool SupportedOS() {
    OSVERSIONINFOEXW v={};
    v.dwOSVersionInfoSize=sizeof v;
    v.dwMajorVersion=10; v.dwBuildNumber=14393;
    DWORDLONG mask=0;
    VER_SET_CONDITION(mask,VER_MAJORVERSION,VER_GREATER_EQUAL);
    VER_SET_CONDITION(mask,VER_MINORVERSION,VER_GREATER_EQUAL);
    VER_SET_CONDITION(mask,VER_BUILDNUMBER,VER_GREATER_EQUAL);
    return VerifyVersionInfoW(&v,VER_MAJORVERSION|VER_MINORVERSION|VER_BUILDNUMBER,mask)!=FALSE;
}
static DWORD Framework() {
    DWORD value=0,size=sizeof value;
    return RegGetValueW(HKEY_LOCAL_MACHINE,L"SOFTWARE\\Microsoft\\NET Framework Setup\\NDP\\v4\\Full",
        L"Release",RRF_RT_REG_DWORD,nullptr,&value,&size)==ERROR_SUCCESS?value:0;
}
static int Language() {
    auto lang=GetUserDefaultUILanguage();
    if(PRIMARYLANGID(lang)!=LANG_CHINESE)return 0;
    return lang==0x0804 || lang==0x1004 ? 1 : 2;
}
static int Explain(Support error) {
    const wchar_t *os[]={
        L"Rustype requires 64-bit Windows 10 (version 1607 or later) or Windows 11. Installing .NET or other runtimes cannot make earlier Windows versions compatible.",
        L"Rustype 需要 64 位 Windows 10（1607 或更新版本）或 Windows 11。旧版 Windows 即使安装 .NET 或其他运行库也无法使用。",
        L"Rustype 需要 64 位元 Windows 10（1607 或更新版本）或 Windows 11。舊版 Windows 即使安裝 .NET 或其他執行階段也無法使用。"};
    const wchar_t *net[]={
        L"Install Microsoft .NET Framework 4.8 Runtime, then run Rustype Setup again. Open Microsoft’s download page?",
        L"请安装 Microsoft .NET Framework 4.8 运行时，再重新运行安装程序。要打开微软官方下载页面吗？",
        L"請安裝 Microsoft .NET Framework 4.8 執行階段，再重新執行安裝程式。要開啟微軟官方下載頁面嗎？"};
    if(error==Support::Windows)MessageBoxW(nullptr,os[Language()],L"Rustype",MB_OK|MB_ICONINFORMATION);
    else if(MessageBoxW(nullptr,net[Language()],L"Rustype",MB_YESNO|MB_ICONINFORMATION)==IDYES)
        ShellExecuteW(nullptr,L"open",L"https://dotnet.microsoft.com/download/dotnet-framework/net48",nullptr,nullptr,SW_SHOWNORMAL);
    return ERROR_OLD_WIN_VERSION;
}
// Load only the bundled WPF assembly. The larger ZIP remains mapped by the
// loader, so setup doesn't create or execute a second unpacked installer.
static int Run() {
    using Bind=HRESULT(STDAPICALLTYPE*)(LPCWSTR,LPCWSTR,DWORD,REFCLSID,REFIID,LPVOID*);
    HMODULE clr=LoadLibraryExW(L"mscoree.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
    auto bind=clr?reinterpret_cast<Bind>(GetProcAddress(clr,"CorBindToRuntimeEx")):nullptr;
    if(!bind)return -1;
    mscoree::ICorRuntimeHostPtr runtime;
    if(FAILED(bind(L"v4.0.30319",L"wks",0,__uuidof(mscoree::CorRuntimeHost),
        __uuidof(mscoree::ICorRuntimeHost),reinterpret_cast<void**>(&runtime))) || FAILED(runtime->Start()))return -1;
    IUnknownPtr root;
    mscorlib::_AppDomainPtr domain;
    if(FAILED(runtime->GetDefaultDomain(&root)) ||
       FAILED(root->QueryInterface(__uuidof(mscorlib::_AppDomain),reinterpret_cast<void**>(&domain))))return -1;
    HRSRC ui=FindResourceW(nullptr,MAKEINTRESOURCEW(101),MAKEINTRESOURCEW(10));
    DWORD size=SizeofResource(nullptr,ui);
    auto data=LockResource(LoadResource(nullptr,ui));
    if(!size || !data)return -1;
    SAFEARRAY *buffer=SafeArrayCreateVector(VT_UI1,0,size);
    if(!buffer)return -1;
    memcpy(buffer->pvData,data,size);
    mscorlib::_AssemblyPtr editor;
    HRESULT loaded=domain->Load_3(buffer,&editor);
    SafeArrayDestroy(buffer);
    mscorlib::_MethodInfoPtr entry;
    if(FAILED(loaded) || FAILED(editor->get_EntryPoint(&entry)) || !entry)return -1;
    VARIANT target={},result={};
    if(FAILED(entry->Invoke_3(target,nullptr,&result)) || result.vt!=VT_I4)return -1;
    return result.lVal;
}
int WINAPI wWinMain(HINSTANCE,HINSTANCE,PWSTR args,int) {
    auto support=Check(SupportedOS(),Framework());
    if(support!=Support::Ok)return *args?ERROR_OLD_WIN_VERSION:Explain(support);
    if(FAILED(CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED)))return 1;
    int result=Run();
    CoUninitialize();
    if(result<0 && !*args)MessageBoxW(nullptr,L"Rustype Setup could not start. Check .NET Framework 4.8 and download the installer again.",L"Rustype",MB_OK|MB_ICONERROR);
    return result;
}
