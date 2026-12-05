element_cases! {
    [cite] => r"See \cite{x}.\bibliographystyle{apalike}\bibliography{words}";
    [bibliography] => r"\nocite{x}Body.\bibliography{words}";
    [bibliographystyle] => r"\bibliographystyle{plain}See \cite{x}.\bibliography{words}";
    [citep] => r"See \citep{x}.\bibliographystyle{apalike}\bibliography{words}";
    [nocite] => r"\nocite{x}Selected.\bibliographystyle{apalike}\bibliography{words}";
    [thebibliography] => r"\begin{thebibliography}{9}\bibitem{x} Author.\end{thebibliography}";
    [bibitem] => r"Items \cite{x,y}.\begin{thebibliography}{9}\bibitem{x} First.\bibitem{y} Next.\end{thebibliography}";
    [newblock] => r"\begin{thebibliography}{9}\bibitem{x} Author.\newblock Title.\end{thebibliography}";
}
