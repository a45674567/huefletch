namespace Huefletch.Core;

/// <summary>
/// Values the Windows app shares with the Mac app and the Lightroom plug-in
/// (Shared/contract.json; Scripts/check-parity.py checks them).
/// </summary>
public static class Contract
{
    /// <summary>The plug-in listens here for requests (app → plug-in).</summary>
    public const int RequestPort = 50650;

    /// <summary>The plug-in sends acks, events and results here (plug-in → app).</summary>
    public const int ResponsePort = 50651;

    public const int ProtocolVersion = 5;

    /// <summary>LrToolkitIdentifier of Huefletch.lrplugin.</summary>
    public const string PluginId = "org.huefletch.classic.lightroom";

    public const string PluginBundleName = "Huefletch.lrplugin";

    /// <summary>Folder name under %APPDATA% (settings) and %LOCALAPPDATA% (logs).</summary>
    public const string AppDataFolderName = "Huefletch";

    /// <summary>
    /// Written by the app to %APPDATA%\Huefletch at every start, read by the
    /// plug-in's OpenApp.lua: { "exe": "C:\\…\\Huefletch.exe", "openWithLightroom": true }.
    /// </summary>
    public const string PluginLinkFileName = "plugin-link.json";

    /// <summary>
    /// The bridge token (protocol 5), in %APPDATA%\Huefletch next to
    /// plugin-link.json: created by the app, read by the plug-in's
    /// BridgeToken.lua, carried by every request (<see cref="BridgeToken"/>).
    /// </summary>
    public const string BridgeTokenFileName = "bridge-token";
}
