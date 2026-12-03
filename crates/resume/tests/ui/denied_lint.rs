use resume_rs::resume;

fn main() {
    let _ = resume! {
        #![deny(warnings)]
        resume ferris {
            name: "Ferris Crabsworth";
            skill cobol;
        }
    };
}
