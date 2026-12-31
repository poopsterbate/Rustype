using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using Microsoft.Win32;

namespace Rustype {
    static class Lang {
        internal static readonly string[] Names={"System","English","简体中文","繁體中文"};
        static readonly Dictionary<string,string[]> Words=new Dictionary<string,string[]>(StringComparer.Ordinal);
        internal static int Mode;
        internal static readonly List<string> PackKeys=new List<string>();
        static Lang() {
            string folder=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Rustype","Languages");
            if(Directory.Exists(folder)){
                var list=Directory.GetFiles(folder,"*.rtlang");
                Array.Sort(list,StringComparer.Ordinal);
                foreach(string path in list){
                    string code=Path.GetFileNameWithoutExtension(path);
                    if(System.Text.RegularExpressions.Regex.IsMatch(code,"^[a-z]{2}$"))PackKeys.Add("Pack."+code);
                }
            }
            using(var input=Assembly.GetExecutingAssembly().GetManifestResourceStream("ui.tsv"))
            using(var file=new StreamReader(input)) {
                string row;
                while((row=file.ReadLine())!=null) {
                    var columns=row.Split('\t');
                    if(columns.Length==3)Words[columns[0]]=columns;
                }
            }
            var stored=Registry.GetValue(@"HKEY_CURRENT_USER\Software\Rustype","Language",0);
            if(stored is int && (int)stored>0 && (int)stored<=679)Mode=(int)stored;
        }
        internal static void Choose(int mode) {
            using(var k=Registry.CurrentUser.CreateSubKey(@"Software\Rustype")) k.SetValue("Language", mode);
            Mode=mode;
        }
        internal static int Resolve(string name) {
            string id=name.Replace('_','-').ToLowerInvariant();
            if(id!="zh" && !id.StartsWith("zh-") && !id.StartsWith("yue"))return 1;
            if(id.Contains("hans"))return 2;
            return id.Contains("hant") || id.Contains("-tw") || id.Contains("-hk") || id.Contains("-mo") ||
                   id.Contains("cht") || id.StartsWith("yue") ? 3 : 2;
        }
        internal static string T(string key) {
            string[] row;
            if(key==null || !Words.TryGetValue(key,out row))return key;
            // Administrative dialogs always use a built-in translation.
            int id=Mode>=1 && Mode<=3?Mode:Resolve(CultureInfo.CurrentUICulture.Name);
            return row[id-1];
        }
        internal static string Error(Exception e) {
            string message=e.Message;
            int nl=message.IndexOf('\n');
            if(nl>0)return T(message.Substring(0,nl).TrimEnd())+message.Substring(nl);
            if(e is System.Net.Http.HttpRequestException || e is System.Net.WebException)
                return T("Unable to check for updates. Check your connection and try again.");
            return T(message);
        }
    }
}
