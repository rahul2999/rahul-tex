element_cases! {
    [setcounter] => r"\begin{enumerate}\setcounter{enumi}{3}\item Four\item Five\end{enumerate}";
    [chapter] => r"\chapter{Heading}Body";
    [appendix] => r"\appendix\chapter{Notes}Body";
    [tableofcontents] => r"\tableofcontents\chapter[Short]{Long}\section{Part}Body";
    [contentsname] => r"\renewcommand{\contentsname}{Index}\tableofcontents\chapter{Map}Body";
    [listoffigures] => r"\listoffigures\begin{figure}[H]Mark\caption{Key}\end{figure}";
    [listoftables] => r"\listoftables\begin{table}[H]Mark\caption{Key}\end{table}";
    [addcontentsline] => r"\tableofcontents\chapter*{Preface}\addcontentsline{toc}{chapter}{Preface}Body";
    [pagenumbering] => r"\pagenumbering{roman}One\newpage Two\pagenumbering{arabic}Three";
    [thispagestyle] => r"\thispagestyle{empty}One\newpage Two";
    [newgeometry] => r"One\newgeometry{margin=2in}Two";
    [restoregeometry] => r"One\newgeometry{margin=2in}Two\restoregeometry Three";
    [savegeometry] => r"\savegeometry{first}One\newgeometry{margin=2in}Two\loadgeometry{first}Three";
    [loadgeometry] => r"One\newgeometry{margin=2in}\savegeometry{narrow}Two\restoregeometry Three\loadgeometry{narrow}Four";
    [title] => r"\title{Two\\Lines}\author{A}\date{May}\maketitle Body";
    [author] => r"\title{Atlas}\author{Writer\\Studio}\date{May}\maketitle Body";
    [date] => r"\title{Atlas}\author{Writer}\date{June}\maketitle Body";
    [maketitle] => r"\title{Atlas}\author{Writer}\date{}\maketitle\chapter{Next}Body";
}
