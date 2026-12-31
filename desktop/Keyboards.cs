using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace Rustype {
    // Only the interactive Quick setup path uses TSF. The elevated installer,
    // update task and typing engine don't enumerate or change other profiles.
    internal static class Keyboards {
        const ushort Chinese = 0x0804;
        const uint Processor=1, Enabled=2, ForSession=0x20000000, Enable=1, AnyLanguage=4;
        static readonly Guid Profiles = new Guid("33C53A50-F456-4884-B049-85FD643ECFED");
        static readonly Guid Keyboard = new Guid("34745C63-B2F0-4784-8B67-5E12C8701A31");
        static readonly Guid Rustype = new Guid("128F0DD7-BEC5-4AC0-8916-7E66D4ADA36C");
        static readonly Guid Pinyin = new Guid("F40B4A10-7F29-4844-B6D3-865692494D9E");
        static readonly Guid Microsoft = new Guid("81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E");
        static readonly Guid MicrosoftPinyin = new Guid("FA550B04-5AD7-411F-A5AC-CA038EC515D7");

        [StructLayout(LayoutKind.Sequential)]
        internal struct Profile {
            internal uint Type;
            internal ushort Language;
            internal Guid Class, Id, Category;
            internal IntPtr Substitute;
            internal uint Capabilities;
            internal IntPtr Layout;
            internal uint Flags;
        }
        // msctf.h vtable order. Only the slots used by Quick setup are callable.
        [ComImport,Guid("71c6e74c-0f28-11d8-a82a-00065b84435c"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface Manager {
            [PreserveSig] int Activate(uint type,ushort lang,ref Guid cls,ref Guid id,IntPtr layout,uint flags);
            void DeactivateProfile();void GetProfile();
            [PreserveSig] int Enumerate(ushort lang,out Iterator profiles);
            void ReleaseInputProcessor();void RegisterProfile();void UnregisterProfile();
            [PreserveSig] int Active(ref Guid category,out Profile profile);
        }
        [ComImport,Guid("71c6e74d-0f28-11d8-a82a-00065b84435c"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface Iterator {
            void Unused0();
            [PreserveSig] int Next(uint count,out Profile profile,out uint fetched);
        }
        [ComImport,Guid("1f02b6c5-7842-4ee6-8a0b-9a24183a95ca"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface Names {
            void Unused0();void Unused1();void Unused2();void Unused3();void Unused4();
            void Unused5();void Unused6();void Unused7();void Unused8();
            [PreserveSig] int Describe(ref Guid cls,ushort lang,ref Guid id,[MarshalAs(UnmanagedType.BStr)] out string text);
            [PreserveSig] int CurrentLanguage(out ushort lang);
            [PreserveSig] int ChangeLanguage(ushort lang);
        }

        [DllImport("input.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        static extern bool InstallLayoutOrTip(string tip,uint flags);

        static Manager Open() {
            return (Manager)Activator.CreateInstance(Type.GetTypeFromCLSID(Profiles,true));
        }
        static bool IsCurrent(Manager manager) {
            Guid category=Keyboard;
            Profile profile;
            return manager.Active(ref category,out profile)==0 && profile.Type==Processor &&
                profile.Language==Chinese && profile.Class==Rustype && profile.Id==Pinyin;
        }
        internal static bool Active() {
            try {return IsCurrent(Open());}
            catch(COMException){return false;}
            catch(InvalidCastException){return false;}
        }
        internal static bool Select() {
            try {
                var manager=Open();
                if(IsCurrent(manager))return true;
                Guid cls=Rustype,id=Pinyin;
                // AnyLanguage queues a TIP if the active language is English.
                // Switch the language too, then ask TSF to apply it now.
                int hr=manager.Activate(Processor,Chinese,ref cls,ref id,IntPtr.Zero,ForSession|Enable|AnyLanguage);
                if(hr!=0 || IsCurrent(manager))return hr==0;
                var profiles=(Names)manager;
                ushort language;
                if(profiles.CurrentLanguage(out language)==0 && language!=Chinese)
                    profiles.ChangeLanguage(Chinese);
                return IsCurrent(manager) ||
                    manager.Activate(Processor,Chinese,ref cls,ref id,IntPtr.Zero,ForSession|Enable)==0;
            } catch(COMException){return false;}
              catch(InvalidCastException){return false;}
        }
        internal sealed class Choice {
            internal string Name;
            internal Profile Profile;
            internal bool Removed;
        }
        internal static bool IsOtherPinyin(Profile p,string name) {
            if(p.Language!=Chinese || p.Category!=Keyboard || p.Type!=Processor ||
               p.Class==Rustype || p.Class==Guid.Empty || p.Id==Guid.Empty || (p.Flags&Enabled)==0)return false;
            if(p.Class==Microsoft)return p.Id==MicrosoftPinyin;
            return !string.IsNullOrEmpty(name) && (name.Contains("拼音") ||
                name.IndexOf("pinyin",StringComparison.OrdinalIgnoreCase)>=0 ||
                name.IndexOf("pin yin",StringComparison.OrdinalIgnoreCase)>=0);
        }
        internal static List<Choice> Others() {
            var result=new List<Choice>();
            try {
                var manager=Open();
                Iterator it;
                if(manager.Enumerate(Chinese,out it)!=0 || it==null)return result;
                Profile p;uint count;
                while(it.Next(1,out p,out count)==0 && count==1) {
                    if(p.Type!=Processor || p.Category!=Keyboard || (p.Flags&Enabled)==0 || p.Class==Rustype)continue;
                    string name;
                    if(((Names)manager).Describe(ref p.Class,p.Language,ref p.Id,out name)!=0 || string.IsNullOrWhiteSpace(name))
                        name=p.Class==Microsoft?Lang.T("Microsoft Pinyin"):"";
                    if(IsOtherPinyin(p,name))result.Add(new Choice{Name=name,Profile=p});
                }
            } catch(COMException){}catch(InvalidCastException){}
            return result;
        }
        static bool Listed(Profile p) {
            return Others().Exists(other=>other.Profile.Class==p.Class && other.Profile.Id==p.Id);
        }
        // Change just this user's selected TIP. No COM unregister, language
        // list rewrite, third-party uninstaller or Windows default override.
        internal static bool Change(Choice choice) {
            Profile p=choice.Profile;
            if(!IsOtherPinyin(p,choice.Name) || (!choice.Removed && (!Active() || !Listed(p))))return false;
            string tip="0x0804:"+p.Class.ToString("B")+p.Id.ToString("B");
            if(!InstallLayoutOrTip(tip,choice.Removed?0u:1u))return false;
            choice.Removed=!choice.Removed;
            return true;
        }
    }
}
