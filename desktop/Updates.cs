using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;

namespace Rustype {
    // No network code runs in a TSF process. A mirror is only a transport.
    // It cannot supply the public key, a command, a path or a download URL.
    sealed class Release {
        internal const string Package = "RustypeSetup.exe";
        internal const string Metadata = "Rustype.update";
        internal readonly Version Version;
        internal readonly long Length;
        internal readonly string Digest;
        internal readonly string BaseUrl;
        internal static readonly Version Installed = Assembly.GetExecutingAssembly().GetName().Version;
        internal static string Current { get { return Installed.ToString(3); } }

        Release(string baseUrl, Version version, long length, string digest) {
            BaseUrl = baseUrl;
            Version = version;
            Length = length;
            Digest = digest;
        }

        internal static string Normalize(string address) {
            string a = address.Trim().TrimEnd('/');
            if (a.Length == 0) return "";
            if (Regex.IsMatch(a, @"^[a-zA-Z0-9_-]+/[a-zA-Z0-9_.-]+$")) a = "https://github.com/" + a;
            Uri u;
            if (!Uri.TryCreate(a + "/", UriKind.Absolute, out u) || u.Scheme != "https" ||
                u.UserInfo != "" || u.Query != "" || u.Fragment != "" || u.IsLoopback)
                throw new InvalidDataException("Enter an HTTPS folder or a GitHub owner/repository.");
            if (u.Host == "github.com" && u.Segments.Length == 3)
                return u.AbsoluteUri + "releases/latest/download/";
            return u.AbsoluteUri;
        }

        internal static string Hash(Stream input) {
            using (var sha = SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(input)).Replace("-", "");
        }
        internal static RSACryptoServiceProvider Rsa() {
            var provider = new CspParameters(24) { Flags = CspProviderFlags.CreateEphemeralKey };
            return new RSACryptoServiceProvider(3072, provider) { PersistKeyInCsp = false };
        }
        internal static Release Verify(string address, byte[] bytes) {
            string text = Encoding.ASCII.GetString(bytes);
            var match = Regex.Match(text, @"\A(Rustype-1\n([0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5})\n([0-9]{1,9})\n([A-F0-9]{64})\n)([A-Za-z0-9+/=]{512})\n\z");
            if (!match.Success || bytes.Length > 1024) throw new InvalidDataException("Unrecognized update information.");
            using (var key = Rsa())
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("publisher.xml"))
            using (var reader = new StreamReader(stream)) {
                key.FromXmlString(reader.ReadToEnd());
                if (!key.VerifyData(Encoding.ASCII.GetBytes(match.Groups[1].Value), "SHA256",
                    Convert.FromBase64String(match.Groups[5].Value)))
                    throw new InvalidDataException("The publisher signature is invalid.");
            }
            long length = long.Parse(match.Groups[3].Value, CultureInfo.InvariantCulture);
            if (length <= 0 || length > 250000000) throw new InvalidDataException("Invalid package size.");
            return new Release(address, new Version(match.Groups[2].Value + ".0"), length, match.Groups[4].Value);
        }
        internal void Validate(Stream file) {
            if (file.Length != Length || Hash(file) != Digest)
                throw new InvalidDataException("The installer does not match its signed release.");
        }
        internal static async Task<Release> Check(string address) {
            string url = Normalize(address);
            if (url.Length == 0) throw new InvalidOperationException("Choose a release source first.");
            using (var bytes = new MemoryStream()) {
                await Fetch(url + Metadata, bytes, 1024, null);
                return Verify(url, bytes.ToArray());
            }
        }
        static HttpMessageHandler Transport() {
#if RELEASE_TEST
            return new Fixture();
#else
            // The standalone Framework compiler otherwise opts older Windows
            // installations into legacy TLS defaults that GitHub rejects.
            ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
            return new HttpClientHandler { AllowAutoRedirect = false, UseCookies = false };
#endif
        }
        static async Task Fetch(string url, Stream target, long limit, IProgress<int> progress) {
            using (var handler = Transport())
            using (var client = new HttpClient(handler))
            using (var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(limit <= 1024 ? 20 : 240))) {
                client.DefaultRequestHeaders.UserAgent.ParseAdd("Rustype/" + Current);
                var location = new Uri(url);
                for (int redirects = 0; redirects < 6; redirects++) {
                    if (location.Scheme != "https" || location.IsLoopback || location.UserInfo.Length != 0)
                        throw new InvalidDataException("This update host is not supported.");
                    using (var response = await client.GetAsync(location, HttpCompletionOption.ResponseHeadersRead, timeout.Token).ConfigureAwait(false)) {
                        if ((int)response.StatusCode >= 300 && (int)response.StatusCode < 400 && response.Headers.Location != null) {
                            location = new Uri(location, response.Headers.Location);
                            continue;
                        }
                        response.EnsureSuccessStatusCode();
                        if (response.Content.Headers.ContentLength > limit) throw new InvalidDataException("Unexpected download size.");
                        using (var source = await response.Content.ReadAsStreamAsync().ConfigureAwait(false))
                        using (timeout.Token.Register(() => source.Close())) {
                            var buf = new byte[65536];
                            int read, percent = -1;
                            while ((read = await source.ReadAsync(buf, 0, buf.Length, timeout.Token).ConfigureAwait(false)) != 0) {
                                if (target.Length + read > limit) throw new InvalidDataException("Download exceeds the expected size.");
                                await target.WriteAsync(buf, 0, read, timeout.Token).ConfigureAwait(false);
                                int current = (int)(target.Length * 100 / limit);
                                if (progress != null && current != percent) progress.Report(percent = current);
                            }
                            return;
                        }
                    }
                }
                throw new InvalidDataException("Too many download redirects.");
            }
        }
        // Only the installed, administrator-owned executable runs scheduled
        // installs. The editable mirror setting is for manual updates only.
        static string Product() {
            return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Rustype");
        }
        static bool StillCurrent() {
            string path=Path.Combine(Product(),"RustypeMaintenance.exe");
            return string.Equals(path,Assembly.GetExecutingAssembly().Location,StringComparison.OrdinalIgnoreCase)
                && File.Exists(path) && AssemblyName.GetAssemblyName(path).Version==Installed
                && (File.GetAttributes(Product()) & FileAttributes.ReparsePoint)==0
                && object.Equals(Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Rustype","AutomaticUpdates",1)??1,1);
        }
        internal static async Task<int> Automatic() {
            if (!StillCurrent() || !new System.Security.Principal.WindowsPrincipal(
                System.Security.Principal.WindowsIdentity.GetCurrent()).IsInRole(
                System.Security.Principal.WindowsBuiltInRole.Administrator)) return 1;
            var next=await Check("poopsterbate/Rustype").ConfigureAwait(false);
            if(next.Version>Installed)await next.Install(null,true).ConfigureAwait(false);
            return 0;
        }
        internal async Task Install(IProgress<int> progress,bool automatic=false) {
            if (Version <= Installed) throw new InvalidOperationException("This release is already installed or older.");
            string folder = Path.Combine(automatic ? Product() : Path.GetTempPath(), "Rustype-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(folder);
            string path = Path.Combine(folder, Package);
            try {
                using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None, 65536, true))
                    await Fetch(BaseUrl + Package, output, Length, progress).ConfigureAwait(false);
                // Deny writes and deletes from final validation until setup exits.
                using (var locked = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read)) {
                    Validate(locked);
                    if(automatic && !StillCurrent())return;
                    var start = new ProcessStartInfo(path, "--quiet") {
                        UseShellExecute = !automatic, Verb = automatic ? "" : "runas", CreateNoWindow=automatic, WorkingDirectory = Environment.SystemDirectory
                    };
                    using (var setup = Process.Start(start)) {
                        setup.WaitForExit();
                        if (setup.ExitCode != 0) throw new InvalidOperationException("Setup did not finish. Check Windows permissions and try again.");
                    }
                }
            } finally {
                try { File.Delete(path); Directory.Delete(folder); } catch (IOException) { }
            }
        }
    }
}
