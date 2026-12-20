using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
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
    private readonly ComboBox group = new(), choice = new(), tool = new(), mode = new();
    private readonly TextBlock status = new() { TextWrapping = TextWrapping.Wrap, FontSize=15 };
    private readonly TextBlock hint = new() { TextWrapping=TextWrapping.Wrap };
    private readonly TextBox recipe = new() { TextWrapping=TextWrapping.Wrap, MaxLength=1024 };
    private readonly Canvas pad = new() { Width=258, Height=180, Background=Brushes.Transparent, Focusable=true };
    private readonly DispatcherTimer timer = new() { Interval=TimeSpan.FromMilliseconds(40) };
    private readonly Button link,apply,newMask,refresh,capture;
    private readonly CheckBox verified=new() {Content="I verified the active preset and Amount slider",Foreground=Brushes.WhiteSmoke};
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
        Background=new SolidColorBrush(Color.FromRgb(20,42,45));
        Foreground=Brushes.WhiteSmoke;
        Content=new ScrollViewer { Content=stack, VerticalScrollBarVisibility=ScrollBarVisibility.Auto };
        Add(new TextBlock {Text="Huefletch Studio",FontWeight=FontWeights.SemiBold,FontSize=24});
        Add(group); Add(hint); Add(choice);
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
        link=Button("Link current selection",()=>{Reset(""); Post(null);});
        Add(pad);
        capture=Button("Read listed mask values",()=>Apply(true));
        apply=Button("Apply",()=>Apply(false));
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
            if (Group=="Recipe" && choice.SelectedIndex>=0)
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
        var button=new Button {Content=text,Padding=new Thickness(6)};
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
        Reset("Link the current selection to begin");
        choice.ItemsSource=Group switch {
            "Crop"=>StudioData.Crop,"Filters"=>StudioData.Filters,"Remove"=>StudioData.Remove,"Recipe"=>StudioData.Recipe,
            _=>StudioData.Channels };
        choice.SelectedIndex=0;
        choice.Visibility=VisibleIf(Index>=4 && Group!="Diagnostics");
        link.Content=Group=="Diagnostics"?"Check Lightroom capabilities":"Link current selection";
        apply.Visibility=VisibleIf(Index>=8 && Group!="Diagnostics");
        refresh.Visibility=verified.Visibility=VisibleIf(Group=="Preset");
        capture.Visibility=VisibleIf(Group=="Recipe");
        named.Visibility=VisibleIf(Group=="Filters" && Choice=="Named preset");
        tool.Visibility=newMask.Visibility=mode.Visibility=recipe.Visibility=VisibleIf(Group=="Recipe");
        pad.Visibility=VisibleIf(Index<=8 || Group=="Preset");
        if(Group=="Preset"){Presets();app.RequestPresets();}
        hint.Text=Index<4?"Drag for hue and saturation. Scroll for luminance. Shift or right button takes larger steps."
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
                var cell=new Border {Width=84,Height=58,Background=i==choice.SelectedIndex?Brushes.Teal:Brushes.DarkSlateGray,Child=new TextBlock { Text=StudioData.Crop[i], HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Center }};
                Canvas.SetLeft(cell,i%3*86);Canvas.SetTop(cell,i/3*60);pad.Children.Add(cell);
            }
            return;
        }
        Brush[] colors=[Brushes.Crimson,Brushes.Orange,Brushes.Yellow,Brushes.LimeGreen,Brushes.Turquoise,Brushes.RoyalBlue,Brushes.MediumPurple,Brushes.HotPink];
        for(int i=0;i<8;i++){
            var dot=new System.Windows.Shapes.Ellipse{Width=40,Height=40,Fill=colors[i],Stroke=Brushes.White,StrokeThickness=mixer&&choice.SelectedIndex==i?4:0};
            Canvas.SetLeft(dot,109+Math.Cos(i*Math.PI/4)*69);Canvas.SetTop(dot,70+Math.Sin(i*Math.PI/4)*69);pad.Children.Add(dot);
        }
        var label=new TextBlock { Text=mixer?Choice:Group=="Preset"?"Amount":"Hue × Sat",Width=100,TextAlignment=TextAlignment.Center };
        Canvas.SetLeft(label,79);Canvas.SetTop(label,80);pad.Children.Add(label);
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
            try {fields["values"]=JsonSerializer.Deserialize<Dictionary<string,double>>(recipe.Text)??throw new JsonException();}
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
