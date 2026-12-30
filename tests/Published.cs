using System;
using System.IO;
using Rustype;



class Published {
    static int Main(string[] args) {
        try {
            var release=Release.Check("poopsterbate/Rustype").GetAwaiter().GetResult();
            Console.WriteLine("Verified online release "+release.Version+" from "+release.BaseUrl);
            using(var file=File.OpenRead(Path.Combine("dist",Release.Package))) release.Validate(file);
            Console.WriteLine("Local package matches signed metadata.");
            if(args.Length==1 && args[0]=="--install") {
                release.Install(new Progress<int>()).GetAwaiter().GetResult();
                Console.WriteLine("Installed the authenticated download.");
            }
            return 0;
        } catch (Exception ex) {
            Console.Error.WriteLine(ex.ToString());
            return 1;
        }
    }
}
