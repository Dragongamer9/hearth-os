"""Turns failed JUnit tests into GitHub annotations (CI logs can't be read from the owner's sessions)."""
import pathlib, sys, xml.etree.ElementTree as ET
for f in pathlib.Path(sys.argv[1]).glob("*.xml"):
    for case in ET.parse(f).getroot().iter("testcase"):
        for bad in list(case.iter("failure")) + list(case.iter("error")):
            msg = (bad.get("message") or bad.text or "").strip().splitlines()[0][:300]
            print(f"::error title={case.get('classname')}.{case.get('name')}::{msg}")
