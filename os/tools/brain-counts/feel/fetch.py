import io,json,subprocess,zipfile
def small(run, repo="autonomous-ai/physical-ai"):
    """The small tables of a run, read into memory: nothing is written."""
    ids=subprocess.run(["gh","api",f"repos/{repo}/actions/runs/{run}/artifacts","--jq",'.artifacts[]|select(.name|startswith("small"))|.id'],capture_output=True,text=True,check=True).stdout.split(); out=[]
    for i in ids:
        z=zipfile.ZipFile(io.BytesIO(subprocess.run(["gh","api",f"repos/{repo}/actions/artifacts/{i}/zip"],capture_output=True,check=True).stdout))
        for n in z.namelist():
            if n.endswith("small.json"):
                got=json.loads(z.read(n)); out+=got if isinstance(got,list) else []
    return out
