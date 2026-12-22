import sys, os, math, random
from reportlab.lib.pagesizes import A4, letter
from reportlab.pdfgen import canvas
from reportlab.lib import colors
from PIL import Image
import docx
from docx.shared import Pt, Inches, RGBColor
from docx.enum.text import WD_ALIGN_PARAGRAPH

out = sys.argv[1]
# Photo-like image
w, h = 1800, 1200
img = Image.new('RGB', (w, h))
px = img.load()
random.seed(1)
for y in range(h):
    for x in range(w):
        px[x, y] = (int(128 + 100*math.sin(x/90.0)) , int(128 + 100*math.cos(y/70.0)), int((x*y) % 255 * 0.3 + random.randint(0, 60)))
img.save(os.path.join(out, 'photo.jpg'), quality=95)
img.save(os.path.join(out, 'photo.png'))

p = os.path.join(out, 'sample.pdf')
c = canvas.Canvas(p, pagesize=A4)
W, H = A4
c.setTitle('Quarterly Store Report')
c.setFont('Helvetica-Bold', 20); c.drawString(72, H-80, 'Quarterly Store Report')
c.setFont('Helvetica', 11)
y = H-110
text = ("This report summarizes the inventory movement for the quarter. Sales improved across all branches, "
        "with the strongest growth in fresh produce and household goods. The following table lists the totals per branch.")
import textwrap
for line in textwrap.wrap(text, 90):
    c.drawString(72, y, line); y -= 15
y -= 10
# ruled table 4 cols x 4 rows
cols = [72, 200, 300, 400, 520]
rows = [y, y-22, y-44, y-66, y-88]
for yy in rows: c.line(cols[0], yy, cols[-1], yy)
for xx in cols: c.line(xx, rows[0], xx, rows[-1])
data = [['Branch','Units','Sales','Growth'],['CDO Main','12,450','1.2M','8%'],['Limketkai','9,870','0.9M','5%'],['Uptown','7,210','0.7M','11%']]
for r, row in enumerate(data):
    for k, cell in enumerate(row):
        c.setFont('Helvetica-Bold' if r == 0 else 'Helvetica', 10)
        c.drawString(cols[k]+5, rows[r]-15, cell)
y = rows[-1] - 30
c.setFont('Times-Italic', 12); c.drawString(72, y, 'Note: figures are preliminary and subject to audit.')
c.drawImage(os.path.join(out, 'photo.jpg'), 72, 120, width=300, height=200)
c.setFont('Helvetica', 9); c.drawCentredString(W/2, 40, 'Page 1')
c.showPage()
c.setFont('Helvetica-Bold', 16); c.drawString(72, H-80, 'Second page heading')
c.setFont('Helvetica', 11)
y = H-110
for i in range(25):
    c.drawString(72, y, f'Line {i+1}: The quick brown fox jumps over the lazy dog near the riverbank.'); y -= 15
c.linkURL('https://example.com', (72, H-120, 300, H-100))
c.showPage()
c.setPageRotation(90)
c.setFont('Helvetica', 14); c.drawString(72, H-80, 'Rotated page 3')
c.showPage()
c.save()

# Big image-heavy PDF for compression
p2 = os.path.join(out, 'images.pdf')
c = canvas.Canvas(p2, pagesize=letter)
for i in range(4):
    c.drawImage(os.path.join(out, 'photo.png'), 36, 200, width=540, height=360)
    c.setFont('Helvetica', 14); c.drawString(72, 720, f'Photo page {i+1} with selectable text')
    c.showPage()
c.save()

# DOCX
d = docx.Document()
d.add_heading('Store Operations Memo', 0)
para = d.add_paragraph('This memo explains the ')
r = para.add_run('new closing procedure'); r.bold = True
para.add_run(' for all branches. Please read it ')
r = para.add_run('carefully'); r.italic = True
para.add_run('. ' + 'Supervisors must confirm every step before the store closes for the night. ' * 4)
d.add_heading('Checklist', level=1)
for item in ['Count the cash drawers', 'Lock the stock room', 'Turn off the POS terminals']:
    d.add_paragraph(item, style='List Bullet')
t = d.add_table(rows=3, cols=3)
t.style = 'Table Grid'
for i, row in enumerate([['Task', 'Owner', 'Time'], ['Cash count', 'Cashier', '9:00 PM'], ['Lockup', 'Guard', '9:30 PM']]):
    for k, v in enumerate(row):
        t.cell(i, k).text = v
p = d.add_paragraph('Centered closing line.'); p.alignment = WD_ALIGN_PARAGRAPH.CENTER
d.add_picture(os.path.join(out, 'photo.jpg'), width=Inches(3))
d.save(os.path.join(out, 'memo.docx'))
print('ok')
