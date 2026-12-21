using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Automation;
using Huefletch.App.Design;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using Huefletch.Core;
using Huefletch.App.Services;

namespace Huefletch.App;

internal sealed class StudioWindow : Window
{
    private readonly AppController app;
    private readonly StudioSession session = new();
    private readonly StackPanel stack = new() { Margin = new Thickness(18) };
    private readonly TextBlock connection = new() { FontSize=12, VerticalAlignment=VerticalAlignment.Center };
    private readonly TextBlock workspace = new() { FontWeight=FontWeights.SemiBold, FontSize=20 };
    private readonly ComboBox group = new(), choice = new(), tool = new(), mode = new();
    private readonly TextBlock status = new() { TextWrapping = TextWrapping.Wrap, FontSize=13 };
    private readonly TextBlock hint = new() { TextWrapping=TextWrapping.Wrap };
    private readonly TextBox recipe = new() { TextWrapping=TextWrapping.Wrap, MaxLength=1024 };
    private readonly Canvas pad = new() { Width=258, Height=180, Background=Brushes.Transparent, Focusable=true };
    private readonly DispatcherTimer timer = new() { Interval=TimeSpan.FromMilliseconds(40) };
    private readonly Button link,apply,newMask,refresh,capture;
    private readonly CheckBox verified=new() {Content="I verified the active preset and Amount slider"};
    private readonly TextBox named=new() {MaxLength=128,ToolTip="Exact Lightroom filter preset name"};
    private readonly string[] quick = ["D","F","G","J","H","S","L","B","C","M","P","I","R"];
    private Point? drag;
    private string Group => group.SelectedItem as string ?? "Shadows";
    private string Choice => choice.SelectedItem as string ?? "";
    private int Index => group.SelectedIndex;
    private int x,y,z;
    private long sent;
    private readonly Dictionary<string,string> remembered = new();
    private readonly string path = Path.Combine(AppPaths.DataFolder,"studio-recipes.json");
    private bool mixer => Index is >=4 and <8;
    private bool amountActive;

    public StudioWindow(AppController controller)
    {
        app=controller;
        Title="Huefletch Studio";
        Topmost=true;
        Width=384; Height=640; MinWidth=350; MinHeight=400;
        FontSize=14;
        SetResourceReference(FontFamilyProperty,"Synth.Font.Text");
        UseLayoutRounding=true;
        SourceInitialized+=(_,_)=>Theme.ApplyTitleBar(this);
        SetResourceReference(BackgroundProperty, "Synth.Abyss");
        stack.SetResourceReference(TextBlock.ForegroundProperty, "Synth.Body");
        Content=new ScrollViewer { Content=stack, VerticalScrollBarVisibility=ScrollBarVisibility.Auto };
        var header=new DockPanel();
        DockPanel.SetDock(connection,Dock.Right);
        header.Children.Add(connection);
        header.Children.Add(workspace);
        Add(header);
        AutomationProperties.SetName(group,"Workspace");
        AutomationProperties.SetName(choice,"Selection");
        AutomationProperties.SetName(tool,"Mask tool");
        AutomationProperties.SetName(mode,"Recipe mode");
        AutomationProperties.SetName(recipe,"Local adjustments");
        AutomationProperties.SetName(named,"Filter preset name");
        AutomationProperties.SetLiveSetting(status, System.Windows.Automation.AutomationLiveSetting.Polite);
        foreach(var box in new Control[] { group,choice,tool,mode,recipe,named }) {
            box.MinHeight=32;
            box.Padding=new Thickness(8,5,8,5);
            box.VerticalContentAlignment=VerticalAlignment.Center;
        }
        verified.SetResourceReference(ForegroundProperty,"Synth.Body");
        Add(group); Add(choice);
        refresh=Button("Refresh Lightroom presets",app.RequestPresets);
        Add(verified); Add(named);
        tool.ItemsSource=StudioData.Tools; tool.SelectedIndex=0;
        Add(tool);
        newMask=Button("Create mask in Lightroom",()=>{
            Reset("Finish the mask, then link the selection");
            Post(null,(string)tool.SelectedItem);
        });
        mode.ItemsSource=new[]{"Add","Replace"}; mode.SelectedIndex=0;
        Add(mode); Add(recipe);
        var surface = new Border { CornerRadius=new CornerRadius(8), Padding=new Thickness(0,16,0,16),
            BorderThickness=new Thickness(1), Child=pad };
        surface.SetResourceReference(Border.BackgroundProperty,"Synth.Panel");
        surface.SetResourceReference(Border.BorderBrushProperty,"Synth.GridLine");
        surface.SetBinding(VisibilityProperty,new System.Windows.Data.Binding("Visibility") { Source=pad });
        Add(surface);
        hint.SetResourceReference(TextBlock.ForegroundProperty,"Synth.Steel");
        hint.LineHeight=19;
        Add(hint);
        link=Button("Link selection",()=>{
            if(session.Ready){Reset("Disconnected. Previous edits remain in Lightroom.");return;}
            Reset(""); Post(null);
        });
        link.SetResourceReference(BackgroundProperty,"Synth.Teal");
        link.SetResourceReference(ForegroundProperty,"Synth.OnTeal");
        capture=Button("Read listed mask values",()=>Apply(true));
        apply=Button("Apply",()=>Apply(false));
        status.SetResourceReference(TextBlock.ForegroundProperty,"Synth.Body");
        status.LineHeight=19;
        Add(status);
        var profiles=Button("Profile tools…",()=>ProfileTools.ShowFor(app));
        profiles.ToolTip="Selective backup, restore and preset repair";
        try
        {
            if (File.Exists(path)) remembered=JsonSerializer.Deserialize<Dictionary<string,string>>(File.ReadAllText(path)) ?? new();
        }
        catch (Exception e) when (e is IOException or JsonException or UnauthorizedAccessException) { status.Text="Recipe settings unavailable"; }
        group.ItemsSource=StudioData.Groups;
        group.SelectionChanged+=(_,_)=>Configure();
        choice.SelectionChanged+=(_,_)=>{
            if (Group=="Recipe" && choice.SelectedIndex>=0 && (Choice=="Custom" || choice.SelectedIndex<StudioData.Recipes.Length))
            {
                recipe.Text=Choice=="Custom" ? remembered.GetValueOrDefault("custom","{\"local_Exposure\":0.2}") : StudioData.Recipes[choice.SelectedIndex];
                tool.SelectedIndex=Math.Max(0,Array.IndexOf(StudioData.Tools,remembered.GetValueOrDefault(Choice)));
            }
            named.Visibility=VisibleIf(Group=="Filters" && Choice=="Named preset");
            if (Group=="Preset") Reset("Link before applying a preset");
            x=y=z=0;
            Draw();
        };
        group.SelectedIndex=0;
        app.AckReceived+=Receive;
        app.PresetsChanged+=Presets;
        Closed+=(_,_)=>{timer.Stop();app.AckReceived-=Receive;app.PresetsChanged-=Presets;};
        timer.Tick+=(_,_)=>Tick();
        timer.Start();
        pad.MouseLeftButtonDown+=(_,e)=>{
            pad.Focus();
            var p=e.GetPosition(pad);
            if(mixer)
            {
                var angle=Math.Atan2(p.Y-90,p.X-129);
                if(Math.Pow(p.X-129,2)+Math.Pow(p.Y-90,2)<400)return;
                choice.SelectedIndex=((int)Math.Round(angle*4/Math.PI)+8)%8;
            }
            else if(Group=="Crop" && choice.SelectedIndex<=8)
                choice.SelectedIndex=Math.Clamp((int)(p.Y/60),0,2)*3+Math.Clamp((int)(p.X/86),0,2);
            drag=p;pad.CaptureMouse();
        };
        pad.MouseLeftButtonUp+=(_,_)=>{drag=null;pad.ReleaseMouseCapture();};
        pad.LostMouseCapture+=(_,_)=>drag=null;
        pad.MouseMove+=(_,e)=>{
            if(drag is not Point start)return;
            var p=e.GetPosition(pad);
            int dx=(int)((p.X-start.X)/4),dy=(int)((p.Y-start.Y)/4);
            if(dx==0 && dy==0)return;
            drag=new Point(start.X+dx*4,start.Y+dy*4);
            if (mixer || Group=="Preset" || (Group=="Crop" && Choice=="Rotate")) MoveBy(0,0,dx-dy);
            else MoveBy(dx,Group=="Crop"?dy:-dy,0);
        };
        pad.MouseWheel+=(_,e)=>{MoveBy(0,0,Math.Sign(e.Delta));e.Handled=true;};
        pad.KeyDown+=(_,e)=>{
            if(e.Key==Key.Escape)Reset("Disconnected");
            else if(e.Key is Key.Up or Key.Down)MoveBy(0,0,e.Key==Key.Up?1:-1);
            else if(e.Key is Key.Left or Key.Right && mixer)choice.SelectedIndex=(choice.SelectedIndex+(e.Key==Key.Left?7:1))%8;
            else return;
            e.Handled=true;
        };
        PreviewKeyDown+=(_,e)=>{
            if(session.Busy || e.OriginalSource is TextBox || Keyboard.Modifiers!=ModifierKeys.None || e.IsRepeat)return;
            int target=Array.IndexOf(quick,e.Key.ToString());
            if(target<0)return;
            group.SelectedIndex=target;e.Handled=true;
        };
    }

    private void Add(FrameworkElement view) { view.Margin=new Thickness(0,5,0,5);stack.Children.Add(view); }
    private Button Button(string text,Action action)
    {
        var button=new Button {Content=text,Padding=new Thickness(10,7,10,7),MinHeight=34,
            FontWeight=FontWeights.SemiBold,BorderThickness=new Thickness(1)};
        button.SetResourceReference(BackgroundProperty,"Synth.PanelRaised");
        button.SetResourceReference(ForegroundProperty,"Synth.Body");
        button.SetResourceReference(BorderBrushProperty,"Synth.Outline");
        button.SetResourceReference(TemplateProperty, "Studio.Action");
        button.Click+=(_,_)=>action();Add(button);return button;
    }
    private static Visibility VisibleIf(bool visible)=>visible?Visibility.Visible:Visibility.Collapsed;
    private void Presets()
    {
        if(Group!="Preset")return;
        choice.ItemsSource=app.Presets.Select(p=>p.Group+" / "+p.Name).ToArray();
        choice.SelectedIndex=-1;
    }
    private void Configure()
    {
        workspace.Text=Index<4?"Color grading":mixer?"Color mixer":Group;
        AutomationProperties.SetName(pad,workspace.Text+" adjustment pad");
        Reset(Group=="Diagnostics"?"Ready to check Lightroom.":"Select one photo in Lightroom, then link it.");
        choice.ItemsSource=Group switch {
            "Crop"=>StudioData.Crop,"Filters"=>StudioData.Filters,"Remove"=>StudioData.Remove,"Recipe"=>StudioData.Recipe,
            _=>StudioData.Channels };
        choice.SelectedIndex=0;
        choice.Visibility=VisibleIf(Index>=4 && Group!="Diagnostics");

        apply.Visibility=VisibleIf(Index>=8 && Group!="Diagnostics");
        refresh.Visibility=verified.Visibility=VisibleIf(Group=="Preset");
        capture.Visibility=VisibleIf(Group=="Recipe");
        named.Visibility=VisibleIf(Group=="Filters" && Choice=="Named preset");
        tool.Visibility=newMask.Visibility=mode.Visibility=recipe.Visibility=VisibleIf(Group=="Recipe");
        pad.Visibility=VisibleIf(Index<=8 || Group=="Preset");
        if(Group=="Preset"){Presets();app.RequestPresets();}
        hint.Text=Index<4?"Drag to change hue and saturation. Scroll for luminance. Hold Shift for larger steps."
            :mixer?"Pick a color, then drag or scroll. Left and right arrows select channels."
            :Group switch {
             "Diagnostics"=>"Read available controls for this selection. No changes will be made.",
             "Recipe"=>"Select a finished mask and link. Apply changes only the listed local sliders.",
             "Crop"=>"Drag a handle or center. Scroll to zoom. Select a ratio or Reset and press Apply.",
             "Filters"=>"Library only. Combine filters or restore the last change.",
             "Preset"=>"Apply once, then scroll for Amount if supported.",
             _=>"Open a tool, then complete removal in Lightroom."};
        Draw();
    }
    private void Draw()
    {
        pad.Children.Clear();
        if(Group=="Crop"){
            for(int i=0;i<9;i++){
                var active=i==choice.SelectedIndex;
                var text=new TextBlock { Text=StudioData.Crop[i],HorizontalAlignment=HorizontalAlignment.Center,
                    VerticalAlignment=VerticalAlignment.Center,FontWeight=active?FontWeights.Bold:FontWeights.Normal };
                var cell=new Border {Width=84,Height=58,CornerRadius=new CornerRadius(4),Child=text};
                cell.SetResourceReference(Border.BackgroundProperty,active?"Synth.Teal":"Synth.PanelRaised");
                text.SetResourceReference(TextBlock.ForegroundProperty,active?"Synth.OnTeal":"Synth.Body");
                Canvas.SetLeft(cell,i%3*86);Canvas.SetTop(cell,i/3*60);pad.Children.Add(cell);
            }
            return;
        }
        // Match the mixer hit sectors. Grading uses a continuous spectrum instead.
        if(Index<4){
            var wheel=new System.Windows.Shapes.Ellipse{ Width=176, Height=176, Fill=Spectrum.Value };
            Canvas.SetLeft(wheel,41);Canvas.SetTop(wheel,2);pad.Children.Add(wheel);
        } else if(mixer){
            Brush[] colors=[Brushes.Crimson,Brushes.Orange,Brushes.Gold,Brushes.LimeGreen,Brushes.Turquoise,Brushes.RoyalBlue,Brushes.MediumPurple,Brushes.HotPink];
            for(int i=0;i<8;i++){
                var dot=new System.Windows.Shapes.Ellipse{Width=38,Height=38,Fill=colors[i],
                    StrokeThickness=choice.SelectedIndex==i?3:0,ToolTip=StudioData.Channels[i]};
                dot.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty,"Synth.Ice");
                Canvas.SetLeft(dot,110+Math.Cos(i*Math.PI/4)*69);Canvas.SetTop(dot,71+Math.Sin(i*Math.PI/4)*69);pad.Children.Add(dot);
            }
        }
        var label=new TextBlock { Text=mixer?Choice:Group=="Preset"?"Amount":"Hue × Sat",
            FontWeight=FontWeights.SemiBold,Width=94,TextAlignment=TextAlignment.Center };
        label.SetResourceReference(TextBlock.ForegroundProperty,"Synth.Ice");
        Canvas.SetLeft(label,82);Canvas.SetTop(label,81);pad.Children.Add(label);
    }

    private static readonly Lazy<Brush> Spectrum = new(() => {
        const int size=512;
        var pixels=new byte[size*size*4];
        for(int y=0;y<size;y++)for(int x=0;x<size;x++){
            double dx=x-255.5,dy=y-255.5;
            double radius=Math.Sqrt(dx*dx+dy*dy);
            if(radius<151)continue;
            double hue=Math.Atan2(dx,-dy);
            int i=4*(y*size+x);
            for(int c=0;c<3;c++)
                pixels[i+c]=(byte)(172+76*Math.Cos(hue+(c+1)*Math.PI*2/3));
            pixels[i+3]=(byte)Math.Min(255,(radius-151)*128);
        }
        var image=System.Windows.Media.Imaging.BitmapSource.Create(size,size,96,96,PixelFormats.Bgra32,null,pixels,size*4);
        var brush=new ImageBrush(image);
        brush.Freeze();
        return brush;
    });

    internal void Disconnect()
    {
        drag = null;
        if (pad.IsMouseCaptured) pad.ReleaseMouseCapture();
        Reset("Connection lost. Link the selection again.");
    }

    private void Reset(string text)
    {
        x=y=z=0;amountActive=false;verified.IsChecked=false;session.Cancel(text);status.Text=text;Controls();
    }
    private void Post(Dictionary<string,object>? data,string? newTool=null)
    {
        session.Post(app.Send,Group,data,newTool);sent=Environment.TickCount64;status.Text=session.Status;Controls();
    }
    private void Receive(LightroomAck ack)
    {
        if(!session.Receive(ack))return;
        Controls();
        status.Text=session.Status;
        if(!session.Ready){Reset(session.Status);return;}
        if(ack.Message?.StartsWith("HF5/")==true){pad.Focus();return;}
        if(Group=="Preset")amountActive=true;
        if(Group=="Recipe" && session.Status.StartsWith("Values/",StringComparison.Ordinal)){
            recipe.Text=session.Status[7..];mode.SelectedItem="Replace";
            status.Text="Read the selected local controls.";return;
        }
        if(Group=="Recipe"){
            remembered[Choice]=(string)tool.SelectedItem;
            if(Choice=="Custom")remembered["custom"]=recipe.Text;
            try {Directory.CreateDirectory(AppPaths.DataFolder);File.WriteAllText(path,JsonSerializer.Serialize(remembered));}
            catch(Exception e) when(e is IOException or UnauthorizedAccessException){status.Text="Applied, settings not saved";}
        }
        if(Group=="Recipe" || Group=="Remove")Reset(status.Text);
    }
    private void MoveBy(int a,int b,int c)
    {
        if(!session.Ready || Group=="Preset"&&(!amountActive||verified.IsChecked!=true))return;
        int k=Keyboard.Modifiers.HasFlag(ModifierKeys.Shift)||Mouse.RightButton==MouseButtonState.Pressed?5:1;
        x=Math.Clamp(x+a*k,-40,40);y=Math.Clamp(y+b*k,-40,40);z=Math.Clamp(z+c*k,-40,40);
    }
    private void Controls()
    {
        group.IsEnabled=tool.IsEnabled=recipe.IsEnabled=mode.IsEnabled=refresh.IsEnabled=newMask.IsEnabled=!session.Busy;
        choice.IsEnabled=!session.Busy || mixer || Group=="Crop";
        apply.IsEnabled=session.Ready&&!session.Busy&&!amountActive;
        capture.IsEnabled=session.Ready&&!session.Busy;
        verified.IsEnabled=amountActive&&!session.Busy;
        link.IsEnabled=!session.Busy;
        connection.Text=session.Ready?"Linked":session.Busy?"Checking…":"Unlinked";
        link.Content=session.Ready?"Disconnect":Group=="Diagnostics"?"Check Lightroom capabilities":"Link selection";
    }
    private void Tick()
    {
        Controls();
        if(session.Busy && Environment.TickCount64-sent>5000){Reset("No acknowledgment. Check Lightroom before retrying.");return;}
        if(!session.Ready||session.Busy||x==0&&y==0&&z==0)return;
        int Take(ref int n){int d=Math.Clamp(n,-20,20);n-=d;return d;}
        int a=Take(ref x),b=Take(ref y),c=Take(ref z);
        string handle=Choice;
        if(Group=="Crop" && c!=0 && handle!="Rotate"){handle="Zoom";b=c;}
        if(Group=="Crop" && (choice.SelectedIndex>10 || handle=="Rotate" && c==0))return;
        var data=new Dictionary<string,object>{{"x",a},{"y",b},{"z",c},{"handle",handle},{"choice",Choice}};
        if(Group=="Preset"){
            if(verified.IsChecked!=true || choice.SelectedIndex<0 || choice.SelectedIndex>=app.Presets.Count)return;
            data["presetID"]=app.Presets[choice.SelectedIndex].Id;
            data["confirmed"]=true;
        }
        Post(data);
    }
    private void Apply(bool read)
    {
        var fields=new Dictionary<string,object>{{"choice",Choice},{"x",0},{"y",0},{"z",0},{"handle",Choice}};
        if(Group=="Filters")fields["filterName"]=named.Text.Trim();
        if(Group=="Recipe"){
            if(MessageBox.Show(this,"Is the intended mask finished and selected in Lightroom?",read?"Read mask values":"Apply local recipe",MessageBoxButton.YesNo)!=MessageBoxResult.Yes)return;
            fields["confirmed"]=true;fields["capture"]=read;
            try
            {
                var values = JsonSerializer.Deserialize<Dictionary<string,double>>(recipe.Text) ?? throw new JsonException();
                if (values.Values.Any(value => !double.IsFinite(value))) throw new JsonException();
                fields["values"] = values;
            }
            catch(JsonException){status.Text="Use a JSON object with numeric local sliders";return;}
            fields["mode"]=(string)mode.SelectedItem;
        }
        if(Group=="Preset"){
            if(choice.SelectedIndex<0 || choice.SelectedIndex>=app.Presets.Count)return;
            fields["preset"]=app.Presets[choice.SelectedIndex].Id;
        }
        if(Group=="Crop" && choice.SelectedIndex<11){status.Text="Drag on the panel to change this handle";return;}
        Post(fields);
    }
}
