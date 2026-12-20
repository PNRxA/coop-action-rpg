#!/usr/bin/env python3
"""Mechanical sanity check: format, duration, peak/RMS, active fraction, spectral centroid."""
import glob, json, os, subprocess, sys, wave
import numpy as np
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
def probe(p):
    o = json.loads(subprocess.check_output(["ffprobe","-v","error","-show_entries","stream=codec_name,sample_rate,channels,sample_fmt:format=duration","-of","json",p]))
    return o["streams"][0], float(o["format"]["duration"])
def pcm(p):
    raw = subprocess.check_output(["ffmpeg","-v","error","-i",p,"-ac","1","-ar","44100","-f","s16le","-"])
    return np.frombuffer(raw, np.int16).astype(np.float32)/32768
rows=[]
for p in sorted(glob.glob(f"{ROOT}/godot/assets/audio/**/*.wav", recursive=True)+glob.glob(f"{ROOT}/godot/assets/audio/**/*.ogg", recursive=True)):
    s,d = probe(p); x = pcm(p)
    pk = 20*np.log10(np.abs(x).max()+1e-9); rms = 20*np.log10(np.sqrt((x**2).mean())+1e-9)
    fr = 1024; n=len(x)//fr
    e = 20*np.log10(np.sqrt((x[:n*fr].reshape(n,fr)**2).mean(1))+1e-9) if n else np.array([rms])
    act = float((e > pk-30).mean())
    sp = np.abs(np.fft.rfft(x[:min(len(x),44100*5)])); f=np.fft.rfftfreq(min(len(x),44100*5),1/44100)
    cen = float((sp*f).sum()/(sp.sum()+1e-9))
    flag=[]
    if d<=0.05: flag.append("SHORT")
    if rms < -40: flag.append("QUIET")
    if act < 0.25 and d > 0.4: flag.append("SPARSE")
    rows.append((os.path.relpath(p,ROOT),s["codec_name"],s["sample_rate"],s["channels"],round(d,2),round(pk,1),round(rms,1),round(act,2),int(cen)," ".join(flag)))
    print(*rows[-1], sep="\t")
