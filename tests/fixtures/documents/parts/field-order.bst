% Print entries in title order with a year-based citation label.
ENTRY { title year publisher journal } {} {}
FUNCTION {presort} { title 'sort.key$ := }
FUNCTION {begin.list} { "\begin{thebibliography}{R0000}" write$ newline$ }
FUNCTION {entry.label} { "\bibitem[R" year * "]{" * cite$ * "}" * write$ newline$ }
FUNCTION {book} {
  entry.label
  "\emph{" title * "}" * write$
  " (" year * "). " * publisher * add.period$ write$ newline$
}
FUNCTION {article} {
  entry.label
  title add.period$ write$ " " write$ journal write$
  " (" year * ")." * write$ newline$
}
FUNCTION {end.list} { "\end{thebibliography}" write$ newline$ }
READ
ITERATE {presort}
SORT
EXECUTE {begin.list}
ITERATE {call.type$}
EXECUTE {end.list}
