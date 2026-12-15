import tkinter as tk
from tkinter import messagebox
import os
import shutil
import filecmp

# Ruta base para los recursos del instalador
BASE_DIR = os.path.abspath(os.path.dirname(__file__))
MODPACK_VERSION = "Modpack 0.4"  # Solo se cambia aquí

# Función para cargar el icono
def cargar_icono():
    try:
        icon_path = os.path.join(BASE_DIR, "data/PolyMC/icons/icon.png")
        icon_image = tk.PhotoImage(file=icon_path)
        return icon_image.subsample(8, 8)
    except Exception as e:
        print(f"Error al cargar el icono: {e}")
        return None

# Función para limpiar un directorio específico
def limpiar_directorio(directorio):
    elementos_a_eliminar = ["mods", "resourcepacks", "config", "shaderpacks", "options.txt"]
    for elemento in elementos_a_eliminar:
        ruta = os.path.join(directorio, elemento)
        if os.path.isdir(ruta):
            try:
                shutil.rmtree(ruta)
                print(f"Carpeta eliminada: {ruta}")
            except Exception as e:
                print(f"Error eliminando carpeta {ruta}: {e}")
        elif os.path.isfile(ruta):
            try:
                os.remove(ruta)
                print(f"Archivo eliminado: {ruta}")
            except Exception as e:
                print(f"Error eliminando archivo {ruta}: {e}")

# Función para limpiar la ventana principal
def limpiar_ventana():
    for widget in root.winfo_children():
        widget.destroy()

# Función para comparar directorios y decidir acción automática
def comparar_directorios(origen, destino):
    elementos = ["mods", "resourcepacks", "config", "shaderpacks", "options.txt"]

    if not os.path.exists(destino):
        return "instalar"

    existe_algo = False
    for elem in elementos:
        ruta = os.path.join(destino, elem)
        if os.path.exists(ruta):
            existe_algo = True
            break
    if not existe_algo:
        return "instalar"

    iguales = True
    for elem in elementos:
        ruta_origen = os.path.join(origen, elem)
        ruta_destino = os.path.join(destino, elem)

        if os.path.isdir(ruta_origen):
            if not os.path.isdir(ruta_destino):
                iguales = False
                break
            comparacion = filecmp.dircmp(ruta_origen, ruta_destino)
            if comparacion.left_only or comparacion.right_only or comparacion.diff_files or comparacion.funny_files:
                iguales = False
                break
        elif os.path.isfile(ruta_origen):
            if not os.path.isfile(ruta_destino):
                iguales = False
                break
            if not filecmp.cmp(ruta_origen, ruta_destino, shallow=False):
                iguales = False
                break

    if iguales:
        return "desinstalar"
    else:
        return "actualizar"

# Función para ejecutar acciones para Minecraft Launcher
def ejecutar_accion_minecraft(opcion):
    source_dir = os.path.join(BASE_DIR, "data/PolyMC/instances/SPG_6/.minecraft")
    target_dir = os.path.expandvars("%appdata%/.minecraft")

    if opcion in ("instalar", "actualizar"):
        limpiar_directorio(target_dir)

        for folder in ["mods", "resourcepacks", "config", "shaderpacks"]:
            src = os.path.join(source_dir, folder)
            dst = os.path.join(target_dir, folder)
            if os.path.exists(src):
                try:
                    shutil.copytree(src, dst)
                    print(f"Carpeta copiada: {dst}")
                except Exception as e:
                    print(f"Error copiando carpeta {src} a {dst}: {e}")

        options_file = os.path.join(source_dir, "options.txt")
        if os.path.exists(options_file):
            try:
                shutil.copy2(options_file, target_dir)
                print(f"Archivo copiado: {options_file} a {target_dir}")
            except Exception as e:
                print(f"Error copiando archivo options.txt: {e}")

        messagebox.showinfo("Acción", "Instalación o Actualización completada.")
        root.quit()

    elif opcion == "desinstalar":
        limpiar_directorio(target_dir)
        messagebox.showinfo("Acción", "Desinstalación completada.")
        root.quit()

# Función para ejecutar acciones para PolyMC Launcher
def ejecutar_accion_polymc(opcion):
    source_dir = os.path.join(BASE_DIR, "data/PolyMC/instances/SPG_6")
    polymc_dir = os.path.expandvars("%appdata%/PolyMC/instances/SPG_6")

    if opcion in ("instalar", "actualizar"):
        if os.path.exists(polymc_dir):
            try:
                shutil.rmtree(polymc_dir)
                print(f"Carpeta eliminada: {polymc_dir}")
            except Exception as e:
                print(f"Error eliminando carpeta PolyMC destino {polymc_dir}: {e}")

        try:
            shutil.copytree(source_dir, polymc_dir)
            print(f"Carpeta copiada: {polymc_dir}")
        except Exception as e:
            print(f"Error copiando carpeta {source_dir} a {polymc_dir}: {e}")

        messagebox.showinfo("Acción", "Instalación o Actualización completada.")
        root.quit()

    elif opcion == "desinstalar":
        if os.path.isdir(polymc_dir):
            try:
                shutil.rmtree(polymc_dir)
                print(f"Carpeta eliminada: {polymc_dir}")
            except Exception as e:
                print(f"Error eliminando carpeta PolyMC destino {polymc_dir}: {e}")
        messagebox.showinfo("Acción", "Desinstalación completada.")
        root.quit()

# Función para cargar la GUI de Minecraft Launcher
def cargar_gui_minecraft():
    limpiar_ventana()
    icon_image = cargar_icono()
    if icon_image:
        logo_label = tk.Label(root, image=icon_image)
        logo_label.image = icon_image
        logo_label.pack(pady=5)
    else:
        tk.Label(root, text="SPG 6", font=("Helvetica", 24, "bold"), fg="red").pack(pady=5)

    tk.Label(root, text=f"Bienvenido al instalador simple de SPG 6 {MODPACK_VERSION}", font=("Helvetica", 9)).pack(pady=5)
    tk.Label(root, text="Seleccione la acción", font=("Helvetica", 9), fg="blue").pack(pady=5)

    source_dir = os.path.join(BASE_DIR, "data/PolyMC/instances/SPG_6/.minecraft")
    target_dir = os.path.expandvars("%appdata%/.minecraft")

    accion_auto = comparar_directorios(source_dir, target_dir)

    update_option = tk.StringVar(value=accion_auto)
    options_frame = tk.Frame(root)
    options_frame.pack(pady=10, anchor="w", padx=90)
    tk.Radiobutton(options_frame, text="Instalar", variable=update_option, value="instalar", font=("Helvetica", 10)).pack(anchor="w")
    tk.Radiobutton(options_frame, text="Actualizar", variable=update_option, value="actualizar", font=("Helvetica", 10)).pack(anchor="w")
    tk.Radiobutton(options_frame, text="Desinstalar", variable=update_option, value="desinstalar", font=("Helvetica", 10)).pack(anchor="w")

    button_frame = tk.Frame(root)
    button_frame.place(x=119, y=260)
    tk.Button(button_frame, text="Aceptar", command=lambda: ejecutar_accion_minecraft(update_option.get()), width=10).grid(row=0, column=0, padx=3)
    tk.Button(button_frame, text="Cancelar", command=root.quit, width=10).grid(row=0, column=1, padx=3)

# Función para cargar la GUI de PolyMC Launcher
def cargar_gui_polymc():
    limpiar_ventana()
    icon_image = cargar_icono()
    if icon_image:
        logo_label = tk.Label(root, image=icon_image)
        logo_label.image = icon_image
        logo_label.pack(pady=5)
    else:
        tk.Label(root, text="SPG 6", font=("Helvetica", 24, "bold"), fg="red").pack(pady=5)

    tk.Label(root, text=f"Bienvenido al instalador simple de SPG 6 {MODPACK_VERSION}", font=("Helvetica", 9)).pack(pady=5)
    tk.Label(root, text="Seleccione la acción", font=("Helvetica", 9), fg="blue").pack(pady=5)

    # ✅ Corrección aquí: comparación de directorios .minecraft
    source_dir = os.path.join(BASE_DIR, "data/PolyMC/instances/SPG_6/.minecraft")
    target_dir = os.path.expandvars("%appdata%/PolyMC/instances/SPG_6/.minecraft")

    accion_auto = comparar_directorios(source_dir, target_dir)

    update_option = tk.StringVar(value=accion_auto)
    options_frame = tk.Frame(root)
    options_frame.pack(pady=10, anchor="w", padx=90)
    tk.Radiobutton(options_frame, text="Instalar", variable=update_option, value="instalar", font=("Helvetica", 10)).pack(anchor="w")
    tk.Radiobutton(options_frame, text="Actualizar", variable=update_option, value="actualizar", font=("Helvetica", 10)).pack(anchor="w")
    tk.Radiobutton(options_frame, text="Desinstalar", variable=update_option, value="desinstalar", font=("Helvetica", 10)).pack(anchor="w")

    button_frame = tk.Frame(root)
    button_frame.place(x=119, y=260)
    tk.Button(button_frame, text="Aceptar", command=lambda: ejecutar_accion_polymc(update_option.get()), width=10).grid(row=0, column=0, padx=3)
    tk.Button(button_frame, text="Cancelar", command=root.quit, width=10).grid(row=0, column=1, padx=3)

# Función para iniciar la aplicación
def iniciar():
    limpiar_ventana()
    icon_image = cargar_icono()
    if icon_image:
        logo_label = tk.Label(root, image=icon_image)
        logo_label.image = icon_image
        logo_label.pack(pady=5)
    else:
        tk.Label(root, text="SPG 6", font=("Helvetica", 24, "bold"), fg="red").pack(pady=5)

    tk.Label(root, text=f"Bienvenido al instalador simple de SPG 6 {MODPACK_VERSION}", font=("Helvetica", 9)).pack(pady=5)
    tk.Label(root, text="Seleccione su Launcher", font=("Helvetica", 9), fg="blue").pack(pady=5)

    install_option = tk.StringVar(value="client")
    options_frame = tk.Frame(root)
    options_frame.pack(pady=10, anchor="w", padx=90)
    tk.Radiobutton(options_frame, text="Minecraft Launcher", variable=install_option, value="client", font=("Helvetica", 10)).pack(anchor="w")
    tk.Radiobutton(options_frame, text="PolyMC Launcher", variable=install_option, value="server", font=("Helvetica", 10)).pack(anchor="w")

    button_frame = tk.Frame(root)
    button_frame.place(x=119, y=260)
    tk.Button(button_frame, text="Aceptar", command=lambda: accion_principal(install_option.get()), width=10).grid(row=0, column=0, padx=3)
    tk.Button(button_frame, text="Cancelar", command=root.quit, width=10).grid(row=0, column=1, padx=3)

# Función para manejar la acción principal al presionar "Aceptar"
def accion_principal(opcion):
    if opcion == "client":
        cargar_gui_minecraft()
    elif opcion == "server":
        cargar_gui_polymc()

# Crear la ventana principal
root = tk.Tk()
icon_ico_path = os.path.join(BASE_DIR, "data//installer//favicon.ico")
try:
    root.iconbitmap(icon_ico_path)
except Exception as e:
    print(f"No se pudo establecer el ícono de ventana: {e}")
root.title("Modpack Manager 1.7")
root.geometry("410x300")
root.resizable(False, False)
iniciar()
root.mainloop()
