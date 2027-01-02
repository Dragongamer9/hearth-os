// A .NET program that checks itself, in steps: what comes first needs the least of Windows.
int wrong = 0;
void Check(bool ok, string what) { if (!ok) { wrong++; Console.WriteLine("WRONG: " + what); } }
Console.WriteLine("hello from .NET " + Environment.Version);
if (args.Length > 0 && args[0] == "hello") return 0;
if (args.Length > 0 && args[0] == "child") { Console.WriteLine("child " + args[1]); return 7; }
// memory that's cleaned up while others work
var all = Enumerable.Range(0, 8).Select(n => Task.Run(() => { long s = 0; for (int i = 0; i < 200000; i++) { var b = new byte[100 + i % 1000]; s += b.Length; } return s; })).ToArray();
for (int i = 0; i < 20; i++) GC.Collect();
Check(Task.WhenAll(all).Result.All(s => s == all[0].Result), "work given away");
try { object? o = null; o!.ToString(); Check(false, "nothing has no text"); } catch (NullReferenceException) { }
try { int z = args.Length; Console.WriteLine(1 / z); Check(false, "dividing by nothing"); } catch (DivideByZeroException) { }
var d = Path.Combine(Path.GetTempPath(), "net é"); Directory.CreateDirectory(d); var f = Path.Combine(d, "a.txt");
File.WriteAllText(f, "one\ntwo\n"); File.AppendAllText(f, "three\n"); Check(File.ReadAllLines(f).Length == 3 && Directory.GetFiles(d).Length == 1, "files"); File.Delete(f); Check(!File.Exists(f), "the file is gone");
var t = DateTime.UtcNow; Thread.Sleep(50); Check((DateTime.UtcNow - t).TotalMilliseconds is > 45 and < 1000, "sleeping");
Check(System.Text.Json.JsonSerializer.Serialize(new { a = 1, b = "é" }).Contains("\"a\":1"), "json");
Check(System.Text.RegularExpressions.Regex.Replace("a1b22", "[0-9]+", "-") == "a-b-", "patterns");
Check(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(new byte[] { 1 })).StartsWith("4BF5122F"), "sums");
using (var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(Environment.ProcessPath!, new[] { typeof(Program).Assembly.Location, "child", "a b" }) { RedirectStandardOutput = true })!) { var s = p.StandardOutput.ReadToEnd(); p.WaitForExit(); Check(s.Contains("child a b") && p.ExitCode == 7, "another program: " + s + p.ExitCode); }
var l = new System.Net.Sockets.TcpListener(System.Net.IPAddress.Loopback, 0); l.Start(); var give = Task.Run(async () => { using var c = await l.AcceptTcpClientAsync(); await c.GetStream().WriteAsync("ping"u8.ToArray()); });
using (var c = new System.Net.Sockets.TcpClient()) { c.Connect((System.Net.IPEndPoint)l.LocalEndpoint); var b = new byte[9]; int n = c.GetStream().Read(b); Check(n == 4, "the network"); } give.Wait();
Console.WriteLine(wrong == 0 ? "ALL RIGHT" : wrong + " WRONG"); return wrong == 0 ? 0 : 1;
