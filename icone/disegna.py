"""Tre icone per larp-music, disegnate in SVG con le tinte del tema «brace»."""
import math, random, sys
OMBRA,BASE,MEDIO,CALDO,LUCE=[(.17,.06,.34),(.45,.17,.92),(.95,.27,.52),(1.,.58,.26),(1.,.92,.78)]
hx=lambda c:'#%02x%02x%02x'%tuple(round(max(0,min(1,v))*255) for v in c)
mix=lambda a,b,k:tuple(x+(y-x)*k for x,y in zip(a,b))
def ss(a,b,x): t=max(0,min(1,(x-a)/(b-a))); return t*t*(3-2*t)
def brace(l):
    a=mix(OMBRA,BASE,ss(0,.32,l)); a=mix(a,MEDIO,ss(.28,.58,l)); a=mix(a,CALDO,ss(.55,.80,l)); return mix(a,LUCE,ss(.78,1,l))
M=20; L=512-2*M   # margine e lato della piastra
def squircle(m=M,n=5.2,k=160):
    r=256-m; p=[]
    for i in range(k):
        t=2*math.pi*i/k; c,s=math.cos(t),math.sin(t)
        p.append((256+r*math.copysign(abs(c)**(2/n),c),256+r*math.copysign(abs(s)**(2/n),s)))
    return 'M'+'L'.join('%.1f %.1f'%q for q in p)+'Z'
def base(dentro,defs='',orizzonte=(256,470,.55)):
    x,y,f=orizzonte
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<defs>
<clipPath id="t"><path d="{squircle()}"/></clipPath>
<linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#17101f"/><stop offset="1" stop-color="#08050b"/></linearGradient>
<radialGradient id="o" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({x} {y}) scale(330 210)"><stop offset="0" stop-color="{hx(mix(MEDIO,CALDO,.45))}" stop-opacity="{f}"/><stop offset=".45" stop-color="{hx(mix(BASE,MEDIO,.6))}" stop-opacity="{f*.42:.3f}"/><stop offset="1" stop-color="{hx(BASE)}" stop-opacity="0"/></radialGradient>
<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#cdb6ff" stop-opacity=".42"/><stop offset=".4" stop-color="#8a5bff" stop-opacity=".16"/><stop offset="1" stop-color="{hx(CALDO)}" stop-opacity=".34"/></linearGradient>
<filter id="g1" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="9"/></filter>
<filter id="g2" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="30"/></filter>
{defs}</defs>
<g clip-path="url(#t)"><rect width="512" height="512" fill="url(#f)"/><rect width="512" height="512" fill="url(#o)"/>
{dentro}</g>
<path d="{squircle(M+1.5)}" fill="none" stroke="url(#b)" stroke-width="3"/>
</svg>'''
def alone(corpo,a=.55,b=.5): return f'<g filter="url(#g2)" opacity="{b}">{corpo}</g><g filter="url(#g1)" opacity="{a}">{corpo}</g>{corpo}'

# A · nota fatta di caratteri, come la copertina che si decifra
G={ # caratteri 5x5 dal buio alla luce, come la rampa della scena
 1:["01010","11111","01010","11111","01010"], 2:["11111","11011","10101","11011","11111"],
 3:["01110","11011","10001","11011","01110"], 4:["01110","10001","10001","10001","01110"],
 5:["00000","00100","01110","00100","00000"], 6:["11011","00000","01010","00000","11011"], 7:["10010","11010","00000","01011","01001"]}
def carattere(g,X,Y,w,c,o=1):
    p=w/5; d=''
    for j,r in enumerate(G[g]):
        i=0
        while i<5:
            if r[i]=='1':
                e=i
                while e<5 and r[e]=='1': e+=1
                d+=f'M{X+i*p:.1f} {Y+j*p:.1f}h{(e-i)*p:.1f}v{p+.15:.1f}h-{(e-i)*p:.1f}z'; i=e
            else: i+=1
    return f'<path d="{d}" fill="{c}"'+(f' opacity="{o:.2f}"' if o<1 else '')+'/>'
def forma(x,y): # croma, coordinate 0..1 nella piastra: >0 dentro
    a=math.radians(-22); dx,dy=x-.375,y-.725; u=dx*math.cos(a)+dy*math.sin(a); v=-dx*math.sin(a)+dy*math.cos(a)
    testa=(1-math.hypot(u/.178,v/.132))*.13
    gambo=min(x-.468,.548-x,y-.15,.74-y)
    t=(x-.50)/.31; band=-1
    if 0<=t<=1:
        alto=.150+.30*t**1.55; basso=.345+.25*t**1.15; band=min(y-alto,basso-y,.81-x)
    return max(testa,gambo,band)
def nota(n=26,semplice=False):
    random.seed(5); s=L/n; h=random.random; vivi='';spenti='';piena=''
    for j in range(n):
        for i in range(n):
            x,y=(i+.5)/n,(j+.5)/n; X,Y=M+i*s,M+j*s; m=9
            k=sum(forma((i+(a+.5)/5)/n,(j+(b+.5)/5)/n)>0 for a in range(5) for b in range(5))/25
            q=s*.09; w=s-2*q; lontano=ss(.62,.84,x)*ss(.75,.30,y)
            if k>.30:
                l=.60+.40*ss(.16,.70,y)*(.55+.45*k)-.26*lontano+.05*(h()-.5)-(.12 if k<.7 else 0)
                c=hx(brace(max(.34,min(1,l))))
                if semplice: vivi+=f'<rect x="{X:.1f}" y="{Y:.1f}" width="{s+.6:.1f}" height="{s+.6:.1f}" fill="{c}"/>'
                else:
                    g=1 if k>.82 and h()>.10+.5*lontano else 2 if k>.6 else 3 if h()>.5 else 4
                    if g==1: piena+=f'<rect x="{X+q:.1f}" y="{Y+q:.1f}" width="{w:.1f}" height="{w:.1f}" fill="{c}" opacity=".50"/>'
                    vivi+=carattere(g,X+q,Y+q,w,c)
            elif not semplice:
                # bordo che si sta decifrando, poi rune spente
                vicino=max(forma(x+a*.045,y+b*.045) for a in(-1,0,1) for b in(-1,0,1))>0
                if vicino and h()<.42: spenti+=carattere(random.choice((4,3,5)),X+q,Y+q,w,hx(brace(.36+.22*y)),.55+.3*h())
                elif h()<.30: spenti+=carattere(random.choice((4,5,6,7,6)),X+q,Y+q,w,hx(mix(BASE,MEDIO,ss(.5,1,y)*.75)),.14+.26*h())
    return base(spenti+alone(piena+vivi,.50,.62),orizzonte=(200,448,.55))

# B · triangolo di play fatto con le barre del volume
def barre(n=7,vuoto=.34):
    x0,x1,cy,H=104,432,256,336; p=(x1-x0)/(n-1+(1-vuoto)); w=p*(1-vuoto); c=''
    for i in range(n):
        k=i/(n-1); h=H*(1-k*.87); x=x0+i*p; l=.31+.63*k
        c+=f'<rect x="{x:.1f}" y="{cy-h/2:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{w*.2:.1f}" fill="url(#c{i})"/>'
    d=''.join(f'<linearGradient id="c{i}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{hx(brace(.27+.63*i/(n-1)))}"/><stop offset=".5" stop-color="{hx(brace(min(1,.37+.63*i/(n-1))))}"/><stop offset="1" stop-color="{hx(brace(.31+.63*i/(n-1)))}"/></linearGradient>' for i in range(n))
    return base(alone(c,.50,.62),d,orizzonte=(350,470,.50))

# C · vinile più grande della piastra, spicchi di luce e un braccio sottile
def vinile(solchi=15):
    cx,cy,R=196,322,292; c=f'<circle cx="{cx}" cy="{cy}" r="{R+9}" fill="#0a060e"/>'; s=''
    pt=lambda r,a:(cx+r*math.cos(math.radians(a)),cy+r*math.sin(math.radians(a)))
    lw=(R-104)/(solchi-1)*(.42 if solchi>8 else .5)
    for i in range(solchi):
        k=i/(solchi-1); r=104+(R-104)*k
        s+=f'<circle cx="{cx}" cy="{cy}" r="{r:.1f}" fill="none" stroke="url(#s)" stroke-width="{lw:.1f}"/>'
    # due spicchi illuminati, il resto in penombra
    lame=''.join(f'<path d="M{cx} {cy}L{pt(420,a)[0]:.0f} {pt(420,a)[1]:.0f}A420 420 0 0 1 {pt(420,b)[0]:.0f} {pt(420,b)[1]:.0f}z" fill="#fff" opacity="{o}"/>' for a,b,o in((-78,-12,.55),(-66,-24,.75),(-56,-34,1),(102,168,.55),(114,156,.75),(124,146,1)))
    d=f'''<radialGradient id="s" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="{R}"><stop offset=".30" stop-color="{hx(CALDO)}"/><stop offset=".62" stop-color="{hx(MEDIO)}"/><stop offset="1" stop-color="{hx(BASE)}"/></radialGradient>
<mask id="m" maskUnits="userSpaceOnUse" x="-200" y="-200" width="900" height="900"><rect x="-200" y="-200" width="900" height="900" fill="#fff" opacity=".26"/><g filter="url(#g1)">{lame}</g></mask>
<radialGradient id="e" cx=".5" cy=".5" r=".5"><stop offset=".2" stop-color="{hx(LUCE)}"/><stop offset=".62" stop-color="{hx(CALDO)}"/><stop offset="1" stop-color="{hx(mix(MEDIO,CALDO,.35))}"/></radialGradient>'''
    et=f'<circle cx="{cx}" cy="{cy}" r="74" fill="url(#e)"/>'
    return base(c+f'<g mask="url(#m)">{alone(s,.7,.5)}</g>'+alone(et,.6,.7)+f'<circle cx="{cx}" cy="{cy}" r="16" fill="#0d0910"/>',d,orizzonte=(196,322,.45))
V={'A':(nota(),nota(26,True)),'B':(barre(),barre(5,.32)),'C':(vinile(),vinile(6))}
for k,(g,p) in V.items(): open(k+'.svg','w').write(g); open(k+'-piccola.svg','w').write(p)
