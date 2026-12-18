use zenko_art::palette::{LookCfg, make_pal};
use zenko_art::{Look, core, raster, rig, sit};
fn save(path:&str, img:&raster::Image){
    let mut out=format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",img.w,img.h).into_bytes();
    for p in &img.px { out.extend_from_slice(&[p[0],p[1],p[2],p[3]]); }
    std::fs::write(path,out).unwrap();
}
fn main(){
    let lk=Look::default();
    let pal=make_pal(&LookCfg{theme:"snow".into(),coat:"".into(),eye_color:"".into(),foxfire_color:"".into(),scarf:"".into(),robe:"".into()});
    let t=core::build_tails(3,2,8,true);
    let f=sit::build_frame("idle",0,None,&[],0,0,&lk);
    save("/tmp/old_sit.pam",&raster::sprite_hd(&[&t,&f],&pal,6,None));
    let w=rig::rig_rows("qwalkL3",3,&[],&lk);
    save("/tmp/old_walk.pam",&raster::sprite_hd(&[&w],&pal,6,None));
}
