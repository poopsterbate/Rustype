using System;
using System.IO;
using System.Reflection;
using Rustype;
using System.Windows;

static class Preview {
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    static void Set(object instance,string field,object value) {
        var f=instance.GetType().GetField(field,Private);
        f.SetValue(instance,f.FieldType.IsEnum?Enum.Parse(f.FieldType,(string)value):value);
    }
    static void Call(object instance,string method,params object[] args) {
        instance.GetType().GetMethod(method,Private).Invoke(instance,args);
    }
    [STAThread]
    static int Main(string[] args){
        var take=typeof(Ui).GetMethod("Snapshot",Private);
        var release=Release.Verify("https://example.org/",File.ReadAllBytes("dist/Rustype.update"));
        foreach(int lang in new[]{1,2,3}){
            Lang.Mode=lang;
            var instance=(Window)Activator.CreateInstance(typeof(Installer),true);
            Call(instance,"Colors",lang==3,-1);
            Call(instance,"Welcome");
            take.Invoke(instance,new object[]{Path.Combine(args[0],"installer-"+lang+".png"),500,409});
            Set(instance,"running",true);
            Call(instance,"Screen","Installing…","Setting up the Windows input method and Rustype Settings.",
                "You can leave your apps open.",null,null,null);
            Call(instance,"ProgressChanged",61);
            take.Invoke(instance,new object[]{Path.Combine(args[0],"installing-"+lang+".png"),500,409});
            Set(instance,"running",false);
            Call(instance,"Screen","Setup couldn’t finish","Check that your account can install Windows input methods and try again.",
                "Windows registration failed.","Retry",new Action(()=>{}),"Windows registration failed.");
            take.Invoke(instance,new object[]{Path.Combine(args[0],"failure-"+lang+".png"),500,409});
            instance.Close();
            var prefs=new Preferences(true){Theme=lang==3?2:1,Accent=lang==2?0x008577:-1};
            var alert=new UpdateNotice(prefs,release);
            if(alert.ShowActivated || alert.ShowInTaskbar)throw new Exception("Alert must not claim focus");
            take.Invoke(alert,new object[]{Path.Combine(args[0],"notice-"+lang+".png"),380,136});
            alert.Close();
            var w=new Settings(prefs,release);
            Set(w,"error","Unable to check for updates. Check your connection and try again.");
            Set(w,"updated",Release.Current);
            foreach(string phase in new[]{"Available","Checking","Current","Downloading","Failed","Canceled","Complete"}){
                Set(w,"state",phase);
                Set(w,"busy",phase=="Downloading" || phase=="Checking");
                Set(w,"percent",63);
                Call(w,"ShowStatus",false);
                take.Invoke(w,new object[]{Path.Combine(args[0],phase+"-"+lang+".png"),780,656});
                if(phase=="Downloading"){
                    Call(w,"ProgressChanged",100);
                    take.Invoke(w,new object[]{Path.Combine(args[0],"verifying-"+lang+".png"),780,656});
                }
            }
            w.Close();
            var reset=new Settings(new Preferences(true){Theme=lang==3?2:1},null);
            Call(reset,"Prompt","Restore defaults","Reset appearance and typing preferences? Your learned words and update settings will stay in place.",new Action(()=>{}));
            take.Invoke(reset,new object[]{Path.Combine(args[0],"restore-"+lang+".png"),780,656});
            reset.Close();
        }
        return 0;
    }
}
