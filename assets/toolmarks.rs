fn tool_mark(id: &str) -> Option<(&'static str, C)> {
    Some(match id {
        "orbitcsvcontract" => ("CV", C::from_rgb(143, 206, 255)),
        "orbitphotosequence" => ("PH", C::from_rgb(246, 187, 115)),
        "orbitfontpaircheck" => ("Aa", C::from_rgb(181, 163, 255)),
        "orbitarchiveplan" => ("AR", C::from_rgb(137, 226, 204)),
        "orbittzoverlap" => ("TZ", C::from_rgb(243, 169, 197)),
        "orbitreceiptsplit" => ("RS", C::from_rgb(187, 230, 132)),
        "orbitprintgrid" => ("PG", C::from_rgb(255, 162, 138)),
        "orbitpastetable" => ("TB", C::from_rgb(119, 214, 232)),
        "orbitsubtitleshift" => ("ST", C::from_rgb(232, 183, 252)),
        "orbitmarkdownassets" => ("MD", C::from_rgb(236, 217, 128)),
        "orbitchapterclock" => ("CH", C::from_rgb(173, 172, 252)),
        "orbitcutlist" => ("CL", C::from_rgb(232, 193, 140)),
        "orbitmanifestdiff" => ("Δ#", C::from_rgb(128, 212, 188)),
        _ => return None,
    })
}
