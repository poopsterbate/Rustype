using System;
using System.IO;
using System.Runtime.InteropServices;

namespace Rustype {
    static class Transfer {
        [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
        static extern IntPtr LoadLibraryExW(string path,IntPtr file,uint flags);
        [DllImport("kernel32.dll",ExactSpelling=true)]
        static extern IntPtr GetProcAddress(IntPtr module,string name);
        [DllImport("kernel32.dll")]
        static extern bool FreeLibrary(IntPtr module);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        delegate int Exchange(byte[] name,int mode,[In,Out] int[] values,UIntPtr count);

        internal static bool Run(string path,int mode,int[] values) {
            var root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Rustype");
            string build;
            using(var marker=File.OpenText(Path.Combine(root,"channel-v1","current.txt")))build=marker.ReadLine();
            if(build==null || !System.Text.RegularExpressions.Regex.IsMatch(build,@"^v[0-9A-F]{16}$"))return false;
            return Invoke(Path.Combine(root,build,"RustypeEngine-x64.dll"),path,mode,values);
        }
        internal static bool Invoke(string library,string path,int mode,int[] values) {
            // Only the installed engine and System32 can resolve dependencies.
            var module=LoadLibraryExW(library,IntPtr.Zero,0x900);
            if(module==IntPtr.Zero)return false;
            try {
                var address=GetProcAddress(module,"rt_transfer");
                if(address==IntPtr.Zero)return false;
                var run=(Exchange)Marshal.GetDelegateForFunctionPointer(address,typeof(Exchange));
                return run(System.Text.Encoding.UTF8.GetBytes(path+"\0"),mode,values,(UIntPtr)values.Length)==1;
            } finally { FreeLibrary(module); }
        }
    }
}
