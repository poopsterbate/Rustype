using System;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Security.Cryptography;
using System.Threading;
using System.Threading.Tasks;

[assembly: System.Reflection.AssemblyVersion("0.0.1.0")]

namespace Rustype {
    sealed class Fixture : HttpMessageHandler {
        internal static bool Tamper,Redirect;
        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken token) {
            var file = request.RequestUri.Segments[request.RequestUri.Segments.Length - 1];
            if(file != Release.Package && file != Release.Metadata) throw new InvalidOperationException();
            if(Redirect) {
                var redirect = new HttpResponseMessage(HttpStatusCode.Redirect);
                redirect.Headers.Location=new Uri("http://example.org/"+file);
                return Task.FromResult(redirect);
            }
            var content = File.ReadAllBytes(Path.Combine("dist",file));
            if(Tamper && file==Release.Package) content[content.Length-1]^=1;
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK){Content=new ByteArrayContent(content)});
        }
    }
    static class CheckRelease {
        static void Reject(Action act) {
            try { act(); } catch(InvalidDataException) { return; }
            throw new InvalidOperationException("Expected rejection");
        }
        static void Main(string[] args) {
            try { Run(args); } catch(Exception ex){ Console.Error.WriteLine(ex.ToString()); Environment.ExitCode=1; }
        }
        static void Run(string[] args) {
            string feed=Release.Normalize("example/rustype");
            if(feed!="https://github.com/example/rustype/releases/latest/download/") throw new InvalidDataException(feed);
            foreach(string url in new[]{"http://example.org","https://user:pass@example.org","file:///foo","https://localhost/","https://example.org/?x=1"}) {
                Reject(()=>Release.Normalize(url));
            }
            var signed=File.ReadAllBytes(Path.Combine("dist",Release.Metadata));
            var next=Release.Check(feed).GetAwaiter().GetResult();
            using(var exe=File.OpenRead(Path.Combine("dist",Release.Package))) next.Validate(exe);
            Console.WriteLine("Pinned release and installer verified "+next.Version);
            signed[signed.Length-10]=(byte)(signed[signed.Length-10]=='a'?'b':'a');
            Reject(()=>Release.Verify(feed,signed));
            Fixture.Redirect=true;Reject(()=>Release.Check(feed).GetAwaiter().GetResult());Fixture.Redirect=false;
            Fixture.Tamper=true;Reject(()=>next.Install(new Progress<int>()).GetAwaiter().GetResult());Fixture.Tamper=false;
            Console.WriteLine("Invalid source, HTTP redirect, forged signature and modified installer rejected.");
            if(args.Length==1 && args[0]=="--install") {
                next.Install(new Progress<int>()).GetAwaiter().GetResult();
                Console.WriteLine("Verified OTA installation completed via test transport.");
            }
        }
    }
}
