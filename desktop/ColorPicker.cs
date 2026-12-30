using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Automation;
using System.Windows.Media;

namespace Rustype {
    sealed class ColorPicker : Ui {
        readonly Slider[] sliders=new Slider[3];
        readonly TextBox[] fields=new TextBox[3];
        readonly Border sample;
        readonly TextBlock hex;
        readonly Button apply;
        bool updating;
        internal int Value;
        internal ColorPicker(int value,bool dark) : base("Custom color",404,356) {
            Colors(dark);
            WindowStartupLocation=WindowStartupLocation.CenterOwner;
            ResizeMode=ResizeMode.NoResize;
            ShowInTaskbar=false;
            Value=value;
            sample=Box(null,Tint(value),8,0,0);
            sample.Width=92;sample.Height=49;
            hex=Text("",15,Muted,Normal);
            var stack=Stack(false,Space(Pair(Stack(false,Text("Custom color",19,TextInk,Bold),Space(hex,0,3,0,0)),sample),0,0,0,18));
            string[] labels={"Red","Green","Blue"};
            for(int i=0;i<3;i++){
                int n=i,number=(value>>(16-i*8))&255;
                var field=fields[i]=new TextBox {Text=number.ToString(),MaxLength=3,Foreground=TextInk,Background=Panel,
                    Width=52,CaretBrush=TextInk,VerticalContentAlignment=VerticalAlignment.Center,
                    HorizontalContentAlignment=HorizontalAlignment.Center,BorderBrush=Line,Padding=new Thickness(5)};
                AutomationProperties.SetName(field,T(labels[i])+" RGB");
                var slider=sliders[i]=new Slider { Minimum=0,Maximum=255,Value=number,TickFrequency=1,
                    IsSnapToTickEnabled=true,IsMoveToPointEnabled=true,VerticalAlignment=VerticalAlignment.Center,Width=190 };
                AutomationProperties.SetName(slider,T(labels[i]));
                field.TextChanged+=(s,e)=>Sync();
                slider.ValueChanged+=(s,e)=>{ if(!updating)fields[n].Text=((int)slider.Value).ToString(); };
                stack.Children.Add(Space(Pair(Text(labels[i],14,TextInk,Normal),Stack(true,Space(slider,0,0,16,0),field)),0,0,0,11));
            }
            apply=Command("Apply",()=>{DialogResult=true;},true);apply.IsDefault=true;
            var cancel=Command("Cancel",()=>{ DialogResult=false; },false);cancel.IsCancel=true;
            var actions=Stack(true,Space(cancel,0,0,9,0),apply);
            actions.HorizontalAlignment=HorizontalAlignment.Right;
            stack.Children.Add(Space(actions,0,9,0,0));
            Content=Box(stack,Bg,0,23,20);
            Sync();
        }
        void Sync() {
            if(updating)return;
            updating=true;
            int result=0; bool valid=true;
            for(int i=0;i<3;i++){
                byte component;
                bool ok=byte.TryParse(fields[i].Text,out component);
                fields[i].BorderBrush=ok?Line:Brushes.IndianRed;
                valid&=ok;
                if(ok)sliders[i].Value=component;
                result=(result<<8)|component;
            }
            if(valid){
                Value=result;sample.Background=Tint(Value);hex.Text="#"+Value.ToString("X6");
            }
            apply.IsEnabled=valid;updating=false;
        }
        internal void Render(string path) {Snapshot(path,388,317);}
    }
}
