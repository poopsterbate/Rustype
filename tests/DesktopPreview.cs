using System;
using System.IO;
using System.Reflection;
using Rustype;
using System.Windows;

static class Preview {
    [STAThread]
    static int Main(string[] args){
        var take=typeof(Ui).GetMethod("Snapshot", BindingFlags.Instance|BindingFlags.NonPublic);
        foreach(int lang in new[]{1,2,3}){
            Lang.Mode=lang;
            var instance=(Window)Activator.CreateInstance(typeof(Installer),true);
            take.Invoke(instance,new object[]{Path.Combine(args[0],"installer-"+lang+".png"),500,409});
            instance.Close();
        }
        return 0;
    }
}
