A claim is a year or more below its evidence.

Undue modesty. You can claim more.

This warns:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    skill rust { claim: 1 year; }
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
        win "Cut latency" proves [rust] { metric: 40%; }
    }
}
```

This is fine:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    skill rust { claim: 3 years; }
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
        win "Cut latency" proves [rust] { metric: 40%; }
    }
}
```
