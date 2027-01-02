// From the repository root:
//   cargo build -p borges-ffi
//   LD_LIBRARY_PATH=$PWD/target/debug dotnet run --project crates/borges-ffi/tests/csharp
// On Windows, copy borges_ffi.dll next to the built program instead.
using System;
using System.Runtime.InteropServices;
using Borges;

static void Check(bool ok, string what)
{
    if (!ok) throw new Exception("failed: " + what);
}

var bus = Interop.borges_bus_new();
var jumped = 0;
var refused = "";
ulong id = 0;

RegisterAll();
// The delegates are now only referenced from Rust.
GC.Collect();
GC.WaitForPendingFinalizers();
GC.Collect();

byte low = 2, high = 9;
Check(Interop.borges_request(bus, "Jump", ref low, 1, ref id) == 0, "request");
Check(Interop.borges_request(bus, "Jump", ref high, 1, ref id) == 0, "request");
Check(Interop.borges_dispatch(bus) == 0, "dispatch");
Check(jumped == 2, "only the low jump is resolved");
Check(refused == "too high", "the reason reaches C#");
Check(Interop.borges_bus_free(bus) == 0, "free");
Console.WriteLine("ok");

unsafe void RegisterAll()
{
    ulong listener = 0;
    Check(Interop.borges_validate(bus, "Jump", 0, (message, refusal) =>
    {
        var m = (BorgesMessage.Unmanaged*)message;
        if (*(byte*)m->data >= 5) Interop.borges_refuse(refusal, "too high");
        return 0;
    }, ref listener) == 0, "validate");

    Check(Interop.borges_resolve(bus, "Jump", (message, outbox) =>
    {
        jumped += *(byte*)((BorgesMessage.Unmanaged*)message)->data;
        return 0;
    }) == 0, "resolve");

    Check(Interop.borges_react(bus, "Rejected<Jump>", 0, (message, outbox) =>
    {
        refused = Marshal.PtrToStringUTF8(((BorgesMessage.Unmanaged*)message)->reason)!;
        return 0;
    }, ref listener) == 0, "react");
}
