use eframe::egui::*;
use sim_core::*;
struct Desk {
    sim: Sim,
    selected: usize,
    run: bool,
    speed: u64,
    upper: bool,
    event: u64,
    rate: f64,
    filter: bool,
}
impl eframe::App for Desk {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui)
    }
}
impl Desk {
    fn draw(&mut self, ui: &mut Ui) {
        let s = &mut self.sim;
        let mut step = 0;
        ui.horizontal(|ui| {
            ui.heading("TANGO / 2410");
            let t = s.state().clock.now;
            ui.strong(format!(
                "Day {}   {:02}:{:02}",
                1 + t / 1440,
                t / 60 % 24,
                t % 60
            ));
            if ui
                .button(if self.run { "Pause" } else { "Resume" })
                .clicked()
            {
                self.run = !self.run
            }
            if ui.button("+1 min").clicked() || ui.input(|i| i.key_pressed(Key::ArrowRight)) {
                step = 1;
                self.run = false
            }
            ui.add(Slider::new(&mut self.speed, 1..=120).text("min/frame"));
            ui.checkbox(&mut self.upper, "Upper floor");
            ui.label(format!(
                "{} events   {:.0} sim s/s",
                s.state().stats.events,
                self.rate
            ));
        });
        if self.run {
            step = self.speed;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80))
        }
        if step > 0 {
            let t = std::time::Instant::now();
            s.advance(s.state().clock.now + step);
            self.rate = step as f64 * 60.0 / t.elapsed().as_secs_f64().max(1e-9)
        }
        ui.separator();
        let data = &s.state().data;
        let height = ui.available_height();
        let width = ui.available_width();
        ui.horizontal_top(|ui|{
ui.allocate_ui(vec2(width*0.65,height),|ui|{
let (rect,_)=ui.allocate_exact_size(vec2(ui.available_width(),height*0.62),Sense::hover());
let paint=ui.painter_at(rect);
let sea=Color32::from_rgb(15,37,46);let mint=Color32::from_rgb(124,219,199);
paint.rect_filled(rect,6,sea);
let local=data.district(s.get(self.selected).room);let point=|x:f64,y:f64|rect.left_top()+vec2((x as f32-data.settlements[local].origin_x as f32+30.)*rect.width()/980.,(y as f32+15.)*rect.height()/835.);
for (j,r) in data.rooms.iter().enumerate(){
if data.district(j)!=local||data.district(r.parent)!=local||j==r.parent{continue}
if (r.z>0.)==self.upper{
for edge in data.leg(j,r.parent).points().windows(2){
paint.line_segment([point(edge[0][0],edge[0][1]),point(edge[1][0],edge[1][1])],Stroke::new(3_f32,Color32::from_gray(99)));}}}
for (j,r) in data.rooms.iter().enumerate(){
if data.district(j)!=local||(r.z>0.)!=self.upper{continue}
let c=point(r.x,r.y);let area=Rect::from_center_size(c,vec2(68.,36.));
paint.rect_filled(area,4,if !data.can_enter(self.selected,j){Color32::DARK_RED}else if r.building=="outside"{sea}else{Color32::from_rgb(41,77,85)});
paint.text(c-vec2(0.,10.),Align2::CENTER_CENTER,&r.name,FontId::proportional(12.),Color32::WHITE);
let p=&data.rooms[r.parent];let delta=point(p.x,p.y)-c;
if delta.length()>0.{paint.circle_filled(c+delta/(delta.y.abs()/18.).max(delta.x.abs()/34.),3.,mint);}
}
for i in 0..data.people.len(){
let pos=s.position(i);
if (data.rooms[pos.surface].z>0.)!=self.upper{continue}
let k=s.occupants(pos.surface).iter().take_while(|&&j|j<i).count();
let c=point(pos.xyz[0],pos.xyz[1])+if s.get(i).act==Act::Travel{Vec2::ZERO}else{vec2((k%6)as f32*12.-30.,9.+12.*(k/6)as f32)};
let hit=ui.interact(Rect::from_center_size(c,Vec2::splat(12.)),ui.id().with(i),Sense::click());
if hit.clicked(){self.selected=i}
hit.on_hover_text(&data.people[i].name);
paint.circle_filled(c,5.,if self.selected==i{Color32::GOLD}else if data.people[i].machine.is_some(){Color32::LIGHT_BLUE}else{mint});}
ui.horizontal(|ui|{ui.strong("EVENTS");ui.checkbox(&mut self.filter,"Selected person only");
if ui.button("Latest").clicked(){self.event=0}});
if self.event!=0{
if let Some(e)=s.state().events.iter().find(|e|e.id==self.event){
ui.horizontal_wrapped(|ui|{ui.label(format!("#{} caused by",e.id));for &p in &e.parents{if ui.link(format!("#{p}")).clicked(){self.event=p}}});
ScrollArea::vertical().id_salt("detail").max_height(65.).show(ui,|ui|{ui.label(&e.detail);});
}else{ui.label("Outside recent history");}}
ScrollArea::vertical().id_salt("events").show(ui,|ui|{
for e in s.state().events.iter().rev().filter(|e|!self.filter||e.actor==self.selected||e.peer==Some(self.selected)).take(120){
if ui.selectable_label(e.id==self.event,format!("#{}   {}   {}   {}   {}",e.id,e.time,data.people[e.actor].name,e.kind,e.detail.split('|').next().unwrap())).clicked(){self.event=e.id}
}});
});
ui.vertical(|ui|{
ui.set_width(width*0.32);
ComboBox::from_id_salt("resident").selected_text(&data.people[self.selected].name).show_ui(ui,|ui|{for p in &data.people{ui.selectable_value(&mut self.selected,p.id,&p.name);}});
let p=&data.people[self.selected];let a=s.get(p.id);
ScrollArea::vertical().id_salt("person").show(ui,|ui|{
ui.heading(format!("{:?} / {}",a.act,data.rooms[a.room].name));
ui.label(format!("{}   {}   {}   Home: {}",p.age,data.bodies[p.body].name,p.role,data.rooms[p.home].name));
ui.label(format!("{}\n{}  /  {}\nGoal: {}\nEnjoys {}   Dislikes {}",p.history,p.skill,p.task,p.goal,p.likes,p.dislikes));
ui.label(format!("Hours spent: {}   For pleasure: {}",a.practice.iter().enumerate().max_by_key(|(_,m)|**m).filter(|(_,m)|**m>0).map_or("none yet".to_string(),|(f,m)|format!("{} {}m",sim_core::Domain::ALL[f].name(),m)),match (p.machine.is_some(),a.hobby){(true,_)=>"no hours of its own".to_string(),(false,Some(k))=>data.hobby(k).name.clone(),(false,None)=>"none in particular".to_string()}));
ui.separator();
if let Some(m)=&p.machine{ui.label(format!("{} / onboard compute {}",m.platform,m.onboard_compute));}ui.label(format!("Sociability {}   Duty {}   Community {}\nHunger {}   Fatigue {}   Strain {}   Thermal gap {}\nEmotion {}   Mood {}",p.social,p.duty,p.community,a.hunger,a.fatigue,a.strain,a.cold,a.emotion,a.mood));
ui.label(format!("Until {}   Next: {}   {:?}",a.end,data.rooms[a.target].name,a.plan));
ui.collapsing("Their days, told",|ui|{ui.label(sim_core::narrative::Follow::recent(s,p.id));});
ui.collapsing("Decision and alternatives",|ui|{ui.label(&a.scores);});
ui.collapsing("Knowledge and observations",|ui|{ui.label(format!("{:?}\n{:?}",a.belief,a.observations));});
ui.collapsing("Memory",|ui|{for (id,n) in a.memories.iter().rev(){if ui.link(format!("#{id} {n}")).clicked(){self.event=*id}}});
ui.strong("RELATIONSHIPS");
for (&id,b) in &a.bonds{if ui.link(format!("{}   trust {:+}   familiarity {}   #{}",data.people[id].name,b.trust,b.familiar,b.cause)).clicked(){self.event=b.cause}}
});});
});
    }
}
fn main() -> eframe::Result {
    let mut sim = Sim::new(42, VILLAGE);
    sim.advance(3 * 1440 + 740);
    eframe::run_native(
        "Terminal Tango | Kettle Reach",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default().with_inner_size([1220., 820.]),
            ..Default::default()
        },
        Box::new(move |_| {
            Ok(Box::new(Desk {
                sim,
                selected: 0,
                run: false,
                speed: 5,
                upper: false,
                event: 0,
                rate: 0.,
                filter: false,
            }))
        }),
    )
}

#[test]
fn layout_and_step() {
    let mut desk = Desk {
        sim: Sim::new(42, VILLAGE),
        selected: 0,
        run: false,
        speed: 1,
        upper: false,
        event: 0,
        rate: 0.,
        filter: false,
    };
    let ctx = Context::default();
    for upper in [false, true] {
        desk.upper = upper;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 820.))),
            ..Default::default()
        };
        if upper {
            input.events.push(eframe::egui::Event::Key {
                key: Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
        }
        let output = ctx.run_ui(input, |ui| desk.draw(ui));
        assert!(output.shapes.len() > 20);
    }
    // The panel has to tell the truth about an Icon too: it is on the island's
    // hours all day, keeps no pastime, and the skill it shows is the one it
    // arrived with. Resident 0 is a villager, so this is the other arm.
    desk.selected = desk
        .sim
        .state()
        .data
        .people
        .iter()
        .find(|p| p.machine.is_some())
        .unwrap()
        .id;
    let output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 820.))),
            ..Default::default()
        },
        |ui| desk.draw(ui),
    );
    assert!(output.shapes.len() > 20);
    assert_eq!(desk.sim.state().clock.now, 1)
}
