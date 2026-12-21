using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;
using Huefletch.App.Design;
using Huefletch.App.Design.Controls;
using System.Windows.Automation;
using Huefletch.Core;
using Huefletch.App.Services;

namespace Huefletch.App;

internal static class ProfileTools
{
    public static void ShowFor(AppController app) => Build(app).ShowDialog();

    internal static Window Build(AppController app)
    {
        var panel = new StackPanel {Margin=new Thickness(24)};
        var w = new Window {Title="Huefletch • Profiles",Content=panel,Topmost=true,Width=450,MinWidth=410,WindowStartupLocation=WindowStartupLocation.CenterScreen,SizeToContent=SizeToContent.Height};
        w.SetResourceReference(FrameworkElement.StyleProperty, "Synth.Window");
        w.SourceInitialized += (_, _) => Theme.ApplyTitleBar(w);
        void Heading(string label)
        {
            var title = SynthText.Title(label, 16);
            title.Margin = new Thickness(0, 12, 0, 4);
            panel.Children.Add(title);
        }
        panel.Children.Add(SynthText.Title("Profile tools", 24));
        Heading("Profile section");
        panel.Children.Add(SynthText.Body("Restoring replaces only the chosen section. Partial exports use defaults for other sections.", 13, color: Ink.Steel));
        var pick=new ComboBox { ItemsSource=ProfileSections.Names,SelectedIndex=0,Margin=new Thickness(0,12,0,8) };
        AutomationProperties.SetName(pick,"Profile section");
        panel.Children.Add(pick);
        string Section() => (string)pick.SelectedItem;
        var backup=Path.Combine(AppPaths.DataFolder,"before-profile-change.json");
        void ActionButton(string title,Action action)
        {
            var b=new Button{Content=title,Margin=new Thickness(0,4,0,4),Padding=new Thickness(5)};
            b.Click+=(_,_)=>{try{action();}catch(Exception ex){MessageBox.Show(w,ex.Message,"Profile unchanged");}};
            panel.Children.Add(b);
        }
        void Commit(Keymap map,string info)
        {
            if(MessageBox.Show(w,info+"\n\nSave a backup and continue?","Confirm changes",MessageBoxButton.YesNo)!=MessageBoxResult.Yes)return;
            KeymapStore.Save(app.Keymap,backup);
            var error=app.UpdateKeymap(map);
            if(error!=null)throw new IOException(error);
            MessageBox.Show(w,"Profile saved.");
        }
        ActionButton("Export section…",()=>{
            var file=new SaveFileDialog {FileName="Huefletch-"+Section()+".json",Filter="JSON profile|*.json"};
            if(file.ShowDialog(w)==true)KeymapStore.Save(ProfileSections.Replace(new Keymap(),app.Keymap,Section()),file.FileName);
        });
        ActionButton("Restore section…",()=>{
            var file=new OpenFileDialog{Filter="JSON profile|*.json"};
            if(file.ShowDialog(w)!=true)return;
            if(new FileInfo(file.FileName).Length>2_000_000)throw new IOException("Profile too large");
            var source=KeymapStore.Decode(File.ReadAllText(file.FileName).Replace("lumerist.cropZoom","huefletch.cropZoom",StringComparison.Ordinal));
            Commit(ProfileSections.Replace(app.Keymap,source,Section()),"Replace "+Section()+" from "+file.SafeFileName+"? Review macro shortcuts before triggering them.");
        });
        Heading("Lightroom presets");
        ActionButton("Refresh Lightroom presets",app.RequestPresets);
        ActionButton("Review missing preset links…",()=>{
            var changes=new List<string>();
            if(app.PresetsTruncated)throw new IOException("Preset list is incomplete");
            var map=ProfileSections.Repair(app.Keymap,app.Presets,changes);
            if(changes.Count==0)MessageBox.Show(w,"No unique replacements. Ambiguous links are unchanged.");
            else Commit(map,string.Join("\n",changes.Distinct()));
        });
        Heading("Recovery");
        ActionButton("Restore previous full profile",()=>Commit(KeymapStore.Decode(File.ReadAllText(backup)),"Restore the last backup?"));
        var done = new Button { Content = "Done", IsCancel = true, MinWidth = 100, HorizontalAlignment = HorizontalAlignment.Right,
            Margin = new Thickness(0, 16, 0, 0) };
        panel.Children.Add(done);
        return w;
    }
}
