from PIL import Image
Image.open("snow.png").convert("RGB").save("../../assets/walls/snow.jpg", quality=88)
