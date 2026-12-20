// The password of a network folder of the library (a NAS share), asked when neither gvfs nor the keyring has it, or when
// it was refused. ask(target, label, message); Connect mounts the share with what was typed (Store.passwordGiven), Cancel
// leaves it unconnected (Store.passwordCancelled). "Remember the password" keeps it in the keyring, where Casier finds it too.
import QtQuick
import Fili.Baladeur
import Fili.UI

FiliDialog {
    id: dlg
    property string target
    property string label
    property string message

    // Over the scanner, which may be waiting for this share
    z: 270
    title: Fili.tr("Connect to “%1”").arg(label)
    confirmLabel: Fili.tr("Connect")
    confirmEnabled: password.text !== ""

    function ask(where, name, why) {
        target = where;
        label = name;
        message = why;
        const uri = Fili.networkUri(where);
        const m = uri.match(/^smb:\/\/([^@\/]+)@/);
        user.text = m ? decodeURIComponent(m[1].split(":")[0]) : "";
        password.text = "";
        remember.checked = true;
        open();
        if (user.text === "")
            user.focusField();
        else
            password.focusField();
    }
    onAccepted: Store.passwordGiven(target, user.text.trim(), password.text, remember.checked)
    onRejected: Store.passwordCancelled(target)
    onVisibleChanged: if (!visible)
        password.text = ""

    Text {
        width: dlg.cardWidth - 2 * FiliTheme.space5
        wrapMode: Text.Wrap
        text: Fili.tr("Baladeur needs this network folder to play your music.")
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeList
        color: FiliTheme.text
    }
    Text {
        width: dlg.cardWidth - 2 * FiliTheme.space5
        visible: dlg.message !== ""
        wrapMode: Text.Wrap
        text: dlg.message
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeSmall
        color: FiliTheme.danger
    }
    Text {
        text: Fili.tr("User name")
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeSmall
        color: FiliTheme.muted
    }
    FiliTextField {
        id: user
        width: dlg.cardWidth - 2 * FiliTheme.space5
        tabNext: password
        onAccepted: password.focusField()
    }
    Text {
        text: Fili.tr("Password")
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeSmall
        color: FiliTheme.muted
    }
    FiliTextField {
        id: password
        width: dlg.cardWidth - 2 * FiliTheme.space5
        secret: true
        onAccepted: dlg.accept()
    }
    FiliCheckBox {
        id: remember
        label: Fili.tr("Remember the password")
        onToggled: checked = !checked
    }
}
