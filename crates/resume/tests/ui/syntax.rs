use resume_rs::resume;

fn main() {
    let _ = resume! {
        resume ferris {
            nmae: "Ferris Crabsworth";
            email: 5;
            skill rust { claim: 8years; }
            role acme: &mut Fulltime {
                title: "Staff Engineer"
                org: "Acme";
            }
            hobby "crabs";
        }
    };
}
