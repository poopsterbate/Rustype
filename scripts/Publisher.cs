using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using Rustype;

// Built separately, never shipped. The private material stays under the
// publisher's Windows account and is encrypted with current-user DPAPI.
class Publisher {
    static int Main(string[] args) {
        string folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"RustypePublisher");
        string file = Path.Combine(folder,"release-key.dpapi");
        const string pin = "desktop/publisher.xml";
        using(var key=Release.Rsa()) {
            if(args[0]=="init") {
                if(File.Exists(pin) || File.Exists(file)) throw new InvalidOperationException("Publisher already initialized.");
                Directory.CreateDirectory(folder);
                byte[] raw = key.ExportCspBlob(true);
                try {
                    var encrypted = ProtectedData.Protect(raw,null,DataProtectionScope.CurrentUser);
                    using(var f=new FileStream(file,FileMode.CreateNew,FileAccess.Write)) f.Write(encrypted,0,encrypted.Length);
                } finally { Array.Clear(raw,0,raw.Length); }
                File.WriteAllText(pin,key.ToXmlString(false),Encoding.ASCII);
                return 0;
            }
            bool mac=args[0]=="sign-mac";
            bool linux=args[0]=="sign-linux";
            if(!mac && !linux && args[0]!="sign") return 1;
            string package=linux?"Rustype-Linux.deb":mac?"Rustype.pkg":Release.Package;
            string protocol=linux?"Rustype-Linux-amd64-1":mac?"Rustype-Mac-1":"Rustype-1";
            string metadata=linux?"RustypeLinux.update":mac?"RustypeMac.update":Release.Metadata;
            var decrypted = ProtectedData.Unprotect(File.ReadAllBytes(file),null,DataProtectionScope.CurrentUser);
            try { key.ImportCspBlob(decrypted); } finally { Array.Clear(decrypted,0,decrypted.Length); }
            if(key.ToXmlString(false)!=File.ReadAllText(pin).Trim()) throw new InvalidOperationException("Signing identity does not match the pinned public key.");
            using(var payload=File.OpenRead(Path.Combine("dist",package))) {
                var text=protocol+"\n"+args[1]+"\n"+payload.Length+"\n"+Release.Hash(payload)+"\n";
                var sig=key.SignData(Encoding.ASCII.GetBytes(text),"SHA256");
                if(!key.VerifyData(Encoding.ASCII.GetBytes(text),"SHA256",sig))throw new InvalidDataException("Signature failed verification");
                File.WriteAllText(Path.Combine("dist",metadata),text+Convert.ToBase64String(sig)+"\n",Encoding.ASCII);
            }
        }
        return 0;
    }
}
