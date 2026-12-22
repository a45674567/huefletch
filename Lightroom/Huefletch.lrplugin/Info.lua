return {
    LrSdkVersion = 13.0,
    -- Masks (SDK 11) and the subject/sky/background/people subtypes (SDK 12)
    -- are the newest calls the plug-in relies on.
    LrSdkMinimumVersion = 12.0,
    LrPluginName = "Huefletch",
    LrToolkitIdentifier = "org.huefletch.classic.lightroom",
    -- Shown in Plug-in Manager: after a restart it confirms which build
    -- Lightroom loaded. Keep in sync with the top-level VERSION file: the Mac
    -- build stamps it (Scripts/plugin-version.zsh), the Windows build ships
    -- this file as it is.
    VERSION = { major = 0, minor = 10, revision = 0, display = "0.10.0-preview.12 (protocol 5)" },
    LrInitPlugin = "Init.lua",
    -- Without this Lightroom may load the plug-in lazily, on first use (menu,
    -- Plug-in Manager), and the bridge would not listen until then.
    LrForceInitPlugin = true,
    LrShutdownPlugin = "Shutdown.lua",
    LrExportMenuItems = {
        -- Opens the Huefletch app window (starts the app if needed).
        { title = "Open Huefletch", file = "OpenAppMenu.lua" },
    },
}
