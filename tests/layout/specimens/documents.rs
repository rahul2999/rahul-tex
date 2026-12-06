element_cases! {
    [address] => r"\documentclass{letter}\address{East quay\\North gate}\date{May}
\begin{document}\begin{letter}{West quay}\opening{Team,}Message.\end{letter}\end{document}";
    [signature] => r"\documentclass{letter}\signature{Keeper\\Lead}\date{May}
\begin{document}\begin{letter}{West quay}\opening{Team,}Message.\closing{Yours,}\end{letter}\end{document}";
    [letter] => r"\documentclass{letter}\date{May}
\begin{document}\begin{letter}{West quay}First.\end{letter}\begin{letter}{West quay}Next.\end{letter}\end{document}";
    [opening] => r"\documentclass{letter}\date{May}
\begin{document}\begin{letter}{West quay}\opening{Dear team,}One\par Two\end{letter}\end{document}";
    [closing] => r"\documentclass{letter}\date{May}\signature{K}
\begin{document}\begin{letter}{West quay}Body.\closing{Best wishes,}\end{letter}\end{document}";
    [frame] => r"\documentclass[aspectratio=169]{beamer}
\begin{document}\begin{frame}Slide A\end{frame}\begin{frame}Slide B\end{frame}\end{document}";
    [frametitle] => r"\documentclass[aspectratio=169]{beamer}
\begin{document}\begin{frame}\frametitle{Header}Body.\end{frame}\end{document}";
    [subtitle] => r"\documentclass[aspectratio=169]{beamer}\title{Clouds}\subtitle{Spring}
\begin{document}\frame{\titlepage}\end{document}";
    [institute] => r"\documentclass[aspectratio=169]{beamer}\title{Clouds}\author{North}\institute{Field Lab}
\begin{document}\frame{\titlepage}\end{document}";
    [titlepage] => r"\documentclass[aspectratio=169]{beamer}\title{Atlas}\date{May}
\begin{document}\begin{frame}\titlepage\end{frame}\end{document}";
    [frame_command] => r"\documentclass[aspectratio=169]{beamer}
\begin{document}\frame{First}\frame{Next}\end{document}";
    [ieeeauthorblock_n] => r"\documentclass[conference]{IEEEtran}\title{Atlas}\author{\IEEEauthorblockN{North}}
\begin{document}\maketitle Body.\end{document}";
    [ieeeauthorblock_a] => r"\documentclass[conference]{IEEEtran}\title{Atlas}\author{\IEEEauthorblockN{North}\IEEEauthorblockA{Lab}}
\begin{document}\maketitle Body.\end{document}";
    [author_separator] => r"\documentclass[conference]{IEEEtran}\title{Atlas}\author{\IEEEauthorblockN{North}\and\IEEEauthorblockN{South}}
\begin{document}\maketitle Body.\end{document}";
    [ieeekeywords] => r"\documentclass[conference]{IEEEtran}
\begin{document}\begin{IEEEkeywords}Air, water.\end{IEEEkeywords}Body.\end{document}";
    [abstract_section] => r"\documentclass[conference]{IEEEtran}
\begin{document}\begin{abstract}Summary.\end{abstract}Body.\end{document}";
    [ieeeoverridecommandlockouts] => r"\documentclass[conference]{IEEEtran}\IEEEoverridecommandlockouts
\begin{document}Body.\end{document}";
    [documentclass] => r"\documentclass[10pt]{article}
\begin{document}First\par Next\end{document}";
    [setstretch] => r"\documentclass[10pt]{article}\setstretch{1.4}
\begin{document}First\\Next\end{document}";
    [linespread] => r"\documentclass[10pt]{article}\linespread{1.4}
\begin{document}First\\Next\end{document}";
    [setlist] => r"\documentclass[10pt]{article}\usepackage{enumitem}\setlist[itemize]{leftmargin=*,itemsep=5pt}
\begin{document}\begin{itemize}\item Left\item Lower\end{itemize}\end{document}";
    [pagestyle] => r"\documentclass[10pt]{article}\pagestyle{plain}
\begin{document}Page\end{document}";
    [parindent] => r"\documentclass[10pt]{article}\setlength{\parindent}{0pt}
\begin{document}First\par Next\end{document}";
    [geometry] => r"\documentclass[10pt]{article}\usepackage{geometry}\geometry{margin=2in}
\begin{document}Left\end{document}";
    [graphicspath] => r"\documentclass[10pt]{article}\usepackage{graphicx}\graphicspath{{images/}}
\begin{document}\includegraphics[width=20pt]{spot}\end{document}";
    [hypersetup] => r"\documentclass[10pt]{article}\usepackage{hyperref}\hypersetup{colorlinks=true,urlcolor=red}
\begin{document}\href{https://example.org}{Visit}\end{document}";
    [declare_math_operator] => r"\documentclass[10pt]{article}\usepackage{amsmath}\DeclareMathOperator{\rate}{rate}
\begin{document}$\rate x$\end{document}";
    [input] => r"\documentclass[10pt]{article}
\begin{document}One\input{insert}Two\end{document}";
    [include_file] => r"\documentclass[10pt]{article}
\begin{document}One\include{insert}Two\end{document}";
    [newcommand] => r"\documentclass[10pt]{article}\newcommand{\badge}[1]{\textbf{#1}}
\begin{document}L\badge{M}R\end{document}";
    [providecommand] => r"\documentclass[10pt]{article}\providecommand{\badge}{First}\providecommand{\badge}{Wrong}
\begin{document}\badge\end{document}";
    [renewcommand] => r"\documentclass[10pt]{article}\newcommand{\badge}{First}\renewcommand{\badge}{Again}
\begin{document}\badge\end{document}";
    [def] => r"\documentclass[10pt]{article}\def\badge{Left}
\begin{document}\badge\end{document}";
    [usepackage] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\stamp{Load}\end{document}";
    [pass_options_to_package] => r"\documentclass[10pt]{article}\PassOptionsToPackage{wide}{markers}\usepackage{markers}
\begin{document}\optionword\end{document}";
    [declare_option] => r"\documentclass[10pt]{article}\usepackage[wide]{markers}
\begin{document}\optionword\par\stamp{Selected}\end{document}";
    [execute_options] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\optionword\end{document}";
    [process_options] => r"\documentclass[10pt]{article}\usepackage[wide]{markers}
\begin{document}\stamp{Chosen}\end{document}";
    [require_package_with_options] => r"\documentclass[10pt]{article}\usepackage[wide]{markers}
\begin{document}\innerword\end{document}";
    [require_package] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}$\begin{matrix}A\\B\end{matrix}$\end{document}";
    [provides_package] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\stamp{Name}\end{document}";
    [needs_tex_format] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\stamp{Format}\end{document}";
    [endinput] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\stamp{Before end}\end{document}";
    [relax] => r"\documentclass[10pt]{article}\usepackage{markers}
\begin{document}\stamp{Done}\end{document}";
    [current_option] => r"\documentclass[10pt]{article}\usepackage[alternate]{markers}
\begin{document}\innerword\end{document}";
    [local_class] => r"\documentclass[10pt,a4paper]{field}\begin{document}\sitename\end{document}";
    [scoped_macro] => r"\documentclass{article}\def\flag#1{A#1}\begin{document}{\def\flag#1{B#1}\flag{x}} \flag{y}\end{document}";
    [conditional_environment] => r"\documentclass{article}\newenvironment{entry}[1]{\textbf{#1}: }{ Done.}\begin{document}\begin{entry}{Signal}\ifnum 7>3 North\else South\fi\end{entry}\end{document}";
    [pdf_info] => r"\documentclass{article}\pdfinfo{/Subject (Survey)}\begin{document}Survey\end{document}";
    [text_ligatures] => r"\documentclass[10pt]{article}\usepackage{lmodern}\begin{document}office field flag\end{document}";
    [font_selection] => r"\documentclass[10pt]{article}\usepackage{fontspec}\setmainfont{Latin Modern Roman}\begin{document}office field flag\end{document}";
    [float_pages] => r"\documentclass{article}\begin{document}\pagenumbering{roman}See page \pageref{g}.\begin{figure}[p]Gauge\caption{Depth}\label{g}\end{figure}More text.\clearpage End.\end{document}";
}
