using Xunit;

namespace Huefletch.Core.Tests;

public class StudioTests
{
    [Fact]
    public void DiagnosticsNeverArmsEditing()
    {
        var session=new StudioSession();
        session.Post(_=>1,"Diagnostics",null);
        Assert.True(session.Receive(new LightroomAck(1,true,"Protocol 5 / Grading 12/12")));
        Assert.Equal("Protocol 5 / Grading 12/12",session.Status);
        Assert.False(session.Ready);
        Assert.False(session.Busy);
    }

    [Fact]
    public void OnlyMatchingAcksUnlockEdits()
    {
        var session=new StudioSession();
        var requests=new List<LightroomRequest>();
        long? Send(LightroomRequest request){requests.Add(request);return requests.Count;}
        session.Post(Send,"Shadows",new());
        Assert.Empty(requests);
        session.Post(Send,"Shadows",null);
        Assert.False(session.Receive(new LightroomAck(0,true,"HF5/other")));
        Assert.True(session.Busy);
        Assert.True(session.Receive(new LightroomAck(1,true,"HF5/token")));
        Assert.True(session.Ready);
        session.Post(Send,"Shadows",new(){{"x",2}});
        session.Post(Send,"Shadows",new(){{"x",3}});
        Assert.Equal(2,requests.Count);
        var cmd=Assert.IsType<LightroomRequestKind.Command>(requests.Last().Kind);
        Assert.Contains("\"seq\":1",cmd.Argument);
        Assert.Contains("token",cmd.Argument);
        session.Receive(new LightroomAck(2,false,"mask changed"));
        Assert.False(session.Ready);
        Assert.False(session.Busy);
    }

    [Fact]
    public void ProfileSectionsAreIndependent()
    {
        var profile=Keymap.StandardLayout();
        var result=ProfileSections.Replace(profile,new Keymap(),"Commands");
        Assert.Empty(result.CommandKeys);
        Assert.NotEmpty(profile.CommandKeys);
        Assert.Equal(profile.Develop.Count,result.Develop.Count);
        Assert.Throws<ArgumentException>(()=>ProfileSections.Replace(profile,new Keymap(),"typo"));
    }

    [Fact]
    public void RepairOnlyMatchesUnambiguousPresets()
    {
        var profile=new Keymap();
        profile.Palette.Favourites=[new(PaletteEntryKind.Preset,"old",null,"Warm")];
        var changes=new List<string>();
        var a=new PresetItem("A","Warm","Folder");
        var b=new PresetItem("B","Warm","Other");
        var ambiguous=ProfileSections.Repair(profile,[a,b],changes);
        Assert.Equal("old",ambiguous.Palette.Favourites[0].Id);
        Assert.Empty(changes);
        var fixedMap=ProfileSections.Repair(profile,[a],changes);
        Assert.Equal("A",fixedMap.Palette.Favourites[0].Id);
        Assert.Single(changes);
        Assert.Equal("old",profile.Palette.Favourites[0].Id);
    }
}
