// A small modal on the kit's FiliDialog: a title, optionally a list to choose from (existing playlists), a text field.
// open(title, text, choices, confirmLabel, fieldLabel); on accepted() read `value` (the trimmed text) and `choice` (-1 when
// nothing was chosen).
import QtQuick
import Fili.Baladeur
import Fili.UI

FiliDialog {
    id: dlg
    property string fieldLabel
    property var choices: []
    property int choice: -1
    readonly property string value: input.text.trim()

    // Same name as the kit's open(): this one takes the content of the prompt
    function open(titleText, initial, list, confirm, label) {
        title = titleText;
        choices = list || [];
        choice = -1;
        confirmLabel = confirm || Fili.tr("OK");
        fieldLabel = label || "";
        input.text = initial || "";
        visible = true;
        input.focusField();
    }
    // Nothing to do with an empty field and no choice
    confirmEnabled: choice >= 0 || value !== ""

    Repeater {
        model: dlg.choices
        FiliChoiceRow {
            required property var modelData
            width: dlg.cardWidth - 2 * FiliTheme.space5
            label: modelData.label
            selected: dlg.choice === modelData.id
            onClicked: dlg.choice = dlg.choice === modelData.id ? -1 : modelData.id
        }
    }
    Text {
        visible: dlg.fieldLabel !== ""
        text: dlg.fieldLabel
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeSmall
        color: FiliTheme.muted
    }
    FiliTextField {
        id: input
        width: parent.width
        onTextChanged: if (text !== "")
            dlg.choice = -1
        onAccepted: dlg.accept()
    }
}
