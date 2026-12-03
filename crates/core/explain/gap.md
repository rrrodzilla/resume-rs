Three or more months are not accounted for.

No role or education covers them. Add what is missing, or explain them.

This warns:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2019-01..2020-01;
    }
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
