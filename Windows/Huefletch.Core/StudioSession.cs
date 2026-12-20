using System.Text.Json;

namespace Huefletch.Core;

/// A single outstanding operation. Unsent motion is accumulated separately by the panel.
public sealed class StudioSession
{
    private string? ticket;
    private long sequence;
    private long? pending;
    private bool arming, diagnostics;
    public bool Busy => pending.HasValue;
    public bool Ready => ticket != null;
    public string Status { get; private set; } = "Link the current selection to begin";

    public void Cancel(string text)
    {
        ticket = null;
        pending = null;
        Status = text;
        sequence = 0;
    }

    public void Post(Func<LightroomRequest,long?> send, string group, Dictionary<string,object>? edit, string? newTool = null)
    {
        if (Busy || (edit != null && !Ready)) return;
        arming = edit == null;
        diagnostics = arming && group == "Diagnostics";
        var data = edit ?? new Dictionary<string,object>();
        data["op"] = arming ? "arm" : "edit";
        if (arming) { ticket = null; data["group"] = group; sequence = 0; }
        else { data["ticket"] = ticket!; data["seq"] = ++sequence; }
        if (arming && group == "Recipe" && newTool != null) data["newTool"] = newTool;
        var argument = JsonSerializer.Serialize(data);
        if (argument.Length > 4096) { Cancel("Request is too large"); return; }
        pending = send(LightroomRequest.Command(LightroomCommandName.Studio, argument));
        if (pending == null) Cancel("Connect to Lightroom first");
        else Status = arming ? "Checking selection…" : "Waiting for Lightroom…";
    }

    public bool Receive(LightroomAck ack)
    {
        if (pending == null || pending != ack.Id) return false;
        pending = null;
        var text = ack.Message ?? "No reply";
        if (!ack.Accepted || diagnostics) Cancel(text);
        else if (arming)
        {
            if (text.StartsWith("HF5/", StringComparison.Ordinal) && text.Length > 4)
            {
                ticket = text[4..];
                Status = "Linked · ready";
            }
            else Cancel("Unexpected bridge response");
        }
        else Status = text;
        return true;
    }
}
