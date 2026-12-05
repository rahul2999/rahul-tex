element_cases! {
    [tabular] => r"\begin{tabular}{|l|r|}A&B\\C&D\\\end{tabular}";
    [hline] => r"\begin{tabular}{|l|r|}A&B\\\hline C&D\\\end{tabular}";
    [cline] => r"\begin{tabular}{|l|r|}A&B\\\cline{2-2}C&D\\\end{tabular}";
    [multicolumn] => r"\begin{tabular}{|l|r|}\multicolumn{2}{|c|}{Together}\\C&D\\\end{tabular}";
    [multirow] => r"\begin{tabular}{|l|r|}\multirow{2}{*}{Tall}&A\\C&D\\\end{tabular}";
    [tabularx] => r"\begin{tabularx}{.6\textwidth}{|X|r|}A&B\\C&D\\\end{tabularx}";
    [toprule] => r"\begin{tabular}{|l|r|}A&B\\\toprule[1pt]C&D\\\end{tabular}";
    [midrule] => r"\begin{tabular}{|l|r|}A&B\\\midrule C&D\\\end{tabular}";
    [bottomrule] => r"\begin{tabular}{|l|r|}A&B\\C&D\\\bottomrule\end{tabular}";
    [cmidrule] => r"\begin{tabular}{|l|r|}A&B\\\cmidrule(lr){1-2}C&D\\\end{tabular}";
    [addlinespace] => r"\begin{tabular}{|l|r|}A&B\\\addlinespace[5pt]C&D\\\end{tabular}";
    [arraystretch] => r"\renewcommand{\arraystretch}{1.6}\begin{tabular}{|l|r|}A&B\\C&D\\\end{tabular}";
    [extrarowheight] => r"\setlength{\extrarowheight}{3pt}\begin{tabular}{|l|r|}A&B\\C&D\\\end{tabular}";
    [figure] => r"Above\par\begin{figure}[H]\centering Mark\caption{Legend}\end{figure}Below";
    [table] => r"Above\par\begin{table}[H]\centering Mark\caption{Legend}\end{table}Below";
    [caption] => r"\begin{figure}[H]Mark\caption[Short]{Long legend}\end{figure}\listoffigures";
    [longtable] => r"\newgeometry{top=4.7in,bottom=4.7in,left=1in,right=1in}\begin{longtable}{l}R0\\R1\\R2\\R3\\R4\\R5\\R6\\R7\\R8\\R9\\\end{longtable}";
    [endfirsthead] => r"\newgeometry{top=4.7in,bottom=4.7in,left=1in,right=1in}\begin{longtable}{l}First\\\endfirsthead Head\\\endhead R0\\R1\\R2\\R3\\R4\\R5\\R6\\R7\\R8\\R9\\\end{longtable}";
    [endhead] => r"\newgeometry{top=4.7in,bottom=4.7in,left=1in,right=1in}\begin{longtable}{l}Every\\\endhead R0\\R1\\R2\\R3\\R4\\R5\\R6\\R7\\R8\\R9\\\end{longtable}";
    [endfoot] => r"\newgeometry{top=4.7in,bottom=4.7in,left=1in,right=1in}\begin{longtable}{l}Foot\\\endfoot R0\\R1\\R2\\R3\\R4\\R5\\R6\\R7\\R8\\R9\\\end{longtable}";
    [endlastfoot] => r"\newgeometry{top=4.7in,bottom=4.7in,left=1in,right=1in}\begin{longtable}{l}Foot\\\endfoot Last\\\endlastfoot R0\\R1\\R2\\R3\\R4\\R5\\R6\\R7\\R8\\R9\\\end{longtable}";
    [includegraphics] => r"\includegraphics[width=30pt]{signal.png}";
    [linewidth] => r"\includegraphics[width=.2\linewidth]{signal.png}";
    [rotatebox] => r"L\rotatebox{30}{M}R";
    [efbox] => r"\efbox{\includegraphics[width=30pt]{signal.png}}";
    [minted] => r"\begin{minted}[linenos,frame=lines]{text}
A
  B

C
\end{minted}";
}
