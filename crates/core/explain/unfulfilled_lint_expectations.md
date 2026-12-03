A declared gap is not a gap.

A role or education covers part of it, or it does not cover the whole of a
gap of three or more months.

This warns:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2019-01..2020-01;
    }
    #[expect(gap, reason = "Parental leave")]
    gap 2019-10..2021-01;
    role globex: &mut FullTime {
        title: "Engineer";
        org: "Globex";
        period: 2021-01..2022-01;
    }
}
```

This is fine:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2019-01..2020-01;
    }
    #[expect(gap, reason = "Parental leave")]
    gap 2020-01..2021-01;
    role globex: &mut FullTime {
        title: "Engineer";
        org: "Globex";
        period: 2021-01..2022-01;
    }
}
```
