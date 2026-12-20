using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;
using Huefletch.Core;
using Huefletch.App.Services;

namespace Huefletch.App;

internal static class ProfileTools
{
    public static void ShowFor(AppController app)
    {
        var panel = new StackPanel {Margin=new Thickness(18)};
        var w = new Window {Title="Huefletch • Profiles",Content=panel,Topmost=true,Width=395,SizeToContent=SizeToContent.Height};
        panel.Children.Add(new TextBlock {Text="Replace one section from a Windows profile. Other sections are preserved. Exported partial profiles use defaults elsewhere.",TextWrapping=TextWrapping.Wrap});
        var pick=new ComboBox { ItemsSource=ProfileSections.Names,SelectedIndex=0,Margin=new Thickness(0,12,0,8) };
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
        ActionButton("Refresh Lightroom presets",app.RequestPresets);
        ActionButton("Review missing preset links…",()=>{
            var changes=new List<string>();
            if(app.PresetsTruncated)throw new IOException("Preset list is incomplete");
            var map=ProfileSections.Repair(app.Keymap,app.Presets,changes);
            if(changes.Count==0)MessageBox.Show(w,"No unique replacements. Ambiguous links are unchanged.");
            else Commit(map,string.Join("\n",changes.Distinct()));
        });
        ActionButton("Restore previous full profile",()=>Commit(KeymapStore.Decode(File.ReadAllText(backup)),"Restore the last backup?"));
        w.ShowDialog();
    }
}
